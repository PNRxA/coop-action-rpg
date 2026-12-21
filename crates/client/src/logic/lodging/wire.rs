//! The layout on the network (`GameEvent::Lodging`, protocol v16). The owner sends what their
//! save says; a receiver never trusts it: counts are clamped, unknown ids skipped, positions run
//! through the same placement rules (a piece that doesn't fit is dropped, not a crash), texts
//! cleaned and cut, styles clamped. A layout is bounded on the wire (`LODGING_MAX_*`) and the
//! owner sends at most one every [`SEND_EVERY`] seconds while editing.

use coop_protocol::{
    LODGING_MAX_ITEMS, LODGING_MAX_SHOWN, LODGING_MAX_TEXT, LODGING_MAX_TROPHIES, LodgingItem,
    LodgingLayout,
};

use super::catalog::{Catalog, MOODS, MUSIC};
use super::layout::{Placed, Room};
use super::{DOOR_CLOSED, LodgingSave};

/// The owner's live layout goes out at most this often while editing (changes coalesce).
pub const SEND_EVERY: f32 = 0.25;

/// What a visitor shows: the validated room and the rest of the layout.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shown {
    pub rev: u32,
    pub room: Room,
    pub door: u8,
    pub companion: u8,
    pub trophies: Vec<u16>,
    /// Pieces of the message that were dropped (unknown, misplaced, over a bound).
    pub dropped: usize,
}

/// The owner's layout for the wire.
pub fn to_wire(
    save: &LodgingSave,
    cat: &Catalog,
    trophies: &[u16],
    companion: u8,
) -> LodgingLayout {
    let r = &save.room;
    LodgingLayout {
        rev: save.rev,
        door: save.door,
        wall: r.wall,
        floor: r.floor,
        mood: r.mood,
        music: r.music,
        companion,
        items: r
            .items
            .iter()
            .filter_map(|p| {
                let d = cat.get(&p.key)?;
                Some(LodgingItem {
                    id: d.id,
                    x: p.x,
                    y: p.y,
                    flags: p.flags & 1,
                    shown: p.shown.iter().copied().take(LODGING_MAX_SHOWN).collect(),
                    text: clip(&p.text),
                })
            })
            .take(LODGING_MAX_ITEMS)
            .collect(),
        trophies: trophies
            .iter()
            .copied()
            .take(LODGING_MAX_TROPHIES)
            .collect(),
    }
}

/// Printable ASCII only, at most `LODGING_MAX_TEXT` bytes (outfit codes are URL-safe ASCII).
fn clip(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_graphic())
        .take(LODGING_MAX_TEXT)
        .collect()
}

/// A received layout, validated (see the module docs). Never panics on any input.
pub fn from_wire(l: &LodgingLayout, cat: &Catalog) -> Shown {
    let mut room = Room {
        items: Vec::new(),
        wall: l.wall.min(cat.walls.len().saturating_sub(1) as u8),
        floor: l.floor.min(cat.floors.len().saturating_sub(1) as u8),
        mood: l.mood.min(MOODS.len() as u8 - 1),
        music: l.music.min(MUSIC.len() as u8 - 1),
    };
    let mut dropped = l.items.len().saturating_sub(LODGING_MAX_ITEMS);
    for it in l.items.iter().take(LODGING_MAX_ITEMS) {
        let Some(d) = cat.by_id(it.id) else {
            dropped += 1;
            continue;
        };
        if room.check(cat, d, it.x, it.y, None).is_err() {
            dropped += 1;
            continue;
        }
        let shown = if d.func.is_some_and(super::catalog::Func::displays) {
            it.shown
                .iter()
                .copied()
                .filter(|&id| crate::logic::items::item_def(id).is_some())
                .take(LODGING_MAX_SHOWN)
                .collect()
        } else {
            Vec::new()
        };
        let text = if d.is(super::catalog::Func::Mannequin) {
            clip(&it.text)
        } else {
            String::new()
        };
        room.items.push(Placed {
            key: d.key.clone(),
            x: it.x,
            y: it.y,
            flags: it.flags & 1,
            shown,
            text,
        });
    }
    let mut trophies: Vec<u16> = l
        .trophies
        .iter()
        .copied()
        .take(LODGING_MAX_TROPHIES)
        .filter(|&t| super::trophies::info(t).is_some())
        .collect();
    trophies.sort_unstable();
    trophies.dedup();
    let companion = if crate::logic::cosmetic_catalog::catalog()
        .extra(
            crate::logic::cosmetic_catalog::Extra::Companion,
            l.companion,
        )
        .is_some()
    {
        l.companion
    } else {
        0
    };
    Shown {
        rev: l.rev,
        room,
        door: l.door.min(DOOR_CLOSED),
        companion,
        trophies,
        dropped,
    }
}

#[cfg(test)]
mod tests {
    use super::super::catalog::catalog;
    use super::*;

    fn furnished() -> LodgingSave {
        let cat = catalog();
        let mut s = LodgingSave::default();
        for k in ["oak_table", "weapon_rack", "mannequin", "woven_rug"] {
            s.grant(cat, k);
        }
        s.room.place(cat, "oak_table", 44, 0, 1, 1).unwrap();
        let r = s.room.place(cat, "weapon_rack", 44, 10, 0, 1).unwrap();
        s.room.items[r].shown = vec![101, 102];
        let m = s.room.place(cat, "mannequin", 54, 0, 0, 1).unwrap();
        s.room.items[m].text = "LB1-abcDEF_123".into();
        s.room.place(cat, "woven_rug", 44, 0, 0, 1).unwrap();
        s.room.wall = 3;
        s.room.music = 2;
        s.door = 1;
        s.rev = 17;
        s
    }

    #[test]
    fn a_layout_round_trips() {
        let cat = catalog();
        let s = furnished();
        let wire = to_wire(&s, cat, &[1, 20, 105], 3);
        let bytes = coop_protocol::encode(&wire).unwrap();
        let back: LodgingLayout = coop_protocol::decode(&bytes).unwrap();
        let shown = from_wire(&back, cat);
        assert_eq!(shown.dropped, 0);
        assert_eq!(shown.room, s.room);
        assert_eq!(shown.rev, 17);
        assert_eq!(shown.door, 1);
        assert_eq!(shown.companion, 3);
        assert_eq!(shown.trophies, vec![1, 20, 105]);
    }

    #[test]
    fn hostile_layouts_are_clamped_not_trusted() {
        let cat = catalog();
        let table = cat.get("oak_table").unwrap().id;
        let rack = cat.get("weapon_rack").unwrap().id;
        let stool = cat.get("plain_stool").unwrap().id;
        let mut items = vec![
            // Fine.
            LodgingItem {
                id: table,
                x: 30,
                y: 0,
                flags: 0xff,
                shown: vec![101; 50],
                text: "x".repeat(10_000),
            },
            // Overlaps the table.
            LodgingItem {
                id: table,
                x: 31,
                y: 0,
                ..Default::default()
            },
            // Outside the room, unknown, in the trophy board, floating.
            LodgingItem {
                id: stool,
                x: 250,
                y: 250,
                ..Default::default()
            },
            LodgingItem {
                id: 60_000,
                x: 1,
                y: 0,
                ..Default::default()
            },
            LodgingItem {
                id: rack,
                x: 1,
                y: 10,
                ..Default::default()
            },
            LodgingItem {
                id: stool,
                x: 50,
                y: 9,
                ..Default::default()
            },
            // A rack showing nonsense ids and a text it doesn't take.
            LodgingItem {
                id: rack,
                x: 40,
                y: 10,
                shown: vec![101, 65_535, 0, 102, 103, 104, 105],
                text: "\u{202e}evil".into(),
                ..Default::default()
            },
        ];
        // Far more pieces than allowed.
        for i in 0..1000u32 {
            items.push(LodgingItem {
                id: stool,
                x: (i % 250) as u8,
                y: 0,
                ..Default::default()
            });
        }
        let l = LodgingLayout {
            rev: 9,
            door: 200,
            wall: 99,
            floor: 99,
            mood: 99,
            music: 99,
            companion: 250,
            items,
            trophies: (0..5000u32).map(|t| (t % 70_000) as u16).collect(),
        };
        let s = from_wire(&l, cat);
        let rack_shown = &s
            .room
            .items
            .iter()
            .find(|p| p.key == "weapon_rack")
            .unwrap()
            .shown;
        assert_eq!(rack_shown, &vec![101, 102, 103, 104]);
        let t = s.room.items.iter().find(|p| p.key == "oak_table").unwrap();
        assert!(t.shown.is_empty() && t.text.is_empty() && t.flags == 1);
        assert!(s.room.items.len() <= super::super::layout::MAX_PIECES);
        assert!(s.room.budget_used(cat) <= super::super::layout::BUDGET);
        assert!(s.dropped >= 1007 - LODGING_MAX_ITEMS);
        assert_eq!(s.door, DOOR_CLOSED);
        assert_eq!(usize::from(s.room.wall), cat.walls.len() - 1);
        assert_eq!(usize::from(s.room.music), MUSIC.len() - 1);
        assert_eq!(s.companion, 0);
        assert!(s.trophies.len() <= LODGING_MAX_TROPHIES);
        assert!(
            s.trophies
                .iter()
                .all(|&t| super::super::trophies::info(t).is_some())
        );
        // Whatever arrives, the result follows the rules (re-checking finds nothing to drop).
        let mut again = s.room.clone();
        assert_eq!(again.sanitize(cat, |_| 99), 0);
    }

    #[test]
    fn random_bytes_never_crash_the_receiver() {
        let cat = catalog();
        let mut seed = 0x1234_5678_9abc_def0u64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        let base = coop_protocol::encode(&to_wire(&furnished(), cat, &[1, 2], 1)).unwrap();
        for _ in 0..3000 {
            let mut b = base.clone();
            for _ in 0..1 + next() % 6 {
                let i = (next() as usize) % b.len();
                b[i] = next() as u8;
            }
            if next() % 4 == 0 {
                b.truncate((next() as usize) % b.len());
            }
            if let Ok(l) = coop_protocol::decode::<LodgingLayout>(&b) {
                let s = from_wire(&l, cat);
                assert!(s.room.items.len() <= LODGING_MAX_ITEMS);
            }
        }
    }
}
