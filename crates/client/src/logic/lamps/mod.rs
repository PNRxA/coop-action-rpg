//! Lamps of one's own, the player's side (docs/OWN_LAMPS.md): what a character has mended and built ([`LampSave`]), what
//! a lamp is made of ([`parts`]). Where the posts stand, the work on them and a world's lamps: `coop_sim::lamps`.

pub mod parts;
#[cfg(test)]
mod place;

use std::collections::{BTreeMap, BTreeSet};

use coop_protocol::{Lamp, LampDesign, LampKeeper, PublicId};
use coop_sim::lamps::post;
use coop_sim::zone::Biome;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Share of a bounty at the zone's level that mending a post pays, once.
pub const PAY: f32 = 0.66;

/// A lamp as its keeper knows it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Mine {
    pub foot: u8,
    pub head: u8,
    pub glass: u8,
    pub hung: u8,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub words: String,
    /// The day it was lit (days since 1970).
    pub since: u32,
    /// Hands counted when its keeper last looked, in the world they looked in.
    pub hands: u32,
}

impl Mine {
    pub fn design(&self) -> LampDesign {
        LampDesign {
            foot: self.foot,
            head: self.head,
            glass: self.glass,
            words: self.words.clone(),
        }
    }

    pub fn dress(&mut self, d: &LampDesign, hung: u8) {
        (self.foot, self.head, self.glass) = (d.foot, d.head, d.glass);
        self.hung = hung;
        self.words = d.words.clone();
    }
}

/// `Character::lamps`. Posts are named `<zone>/<number>`.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct LampSave {
    /// Posts this character has put right.
    pub mended: BTreeSet<String>,
    /// The lamps they built, as they last dressed them. In their own world these burn.
    pub mine: BTreeMap<String, Mine>,
    /// Posts they have stood before: on the map from then on.
    pub seen: BTreeSet<String>,
    /// Parts they have been told of, by kind and key.
    pub told: BTreeSet<String>,
    /// How often they warmed their hands at somebody else's.
    pub hands: u32,
    /// The last one they built or dressed: what the next begins with.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<Mine>,
}

/// Field by field, entry by entry: what can't be read costs nothing else.
impl<'de> Deserialize<'de> for LampSave {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        fn words(v: &Value) -> BTreeSet<String> {
            let all = v.as_array().into_iter().flatten();
            all.filter_map(|x| x.as_str().map(str::to_owned)).collect()
        }
        let v = Value::deserialize(d)?;
        let one = |v: &Value| Mine::deserialize(v).ok();
        Ok(Self {
            mended: words(&v["mended"]),
            mine: (v["mine"].as_object().into_iter().flatten())
                .filter_map(|(k, v)| Some((k.clone(), one(v)?)))
                .collect(),
            seen: words(&v["seen"]),
            told: words(&v["told"]),
            hands: v["hands"].as_u64().unwrap_or(0) as u32,
            last: one(&v["last"]),
        })
    }
}

pub fn key(zone: &str, post: u8) -> String {
    format!("{zone}/{post}")
}

/// (Zone, number) of a post's name.
pub fn split(key: &str) -> Option<(&str, u8)> {
    let (zone, n) = key.rsplit_once('/')?;
    Some((zone, n.parse().ok()?))
}

impl LampSave {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn is_mended(&self, zone: &str, post: u8) -> bool {
        self.mended.contains(&key(zone, post))
    }

    /// The regions they have put a lamp right in.
    pub fn regions(&self) -> BTreeSet<Biome> {
        let world = coop_sim::content::Content::built_in();
        (self.mended.iter().filter_map(|k| split(k)))
            .filter_map(|(z, _)| Some(world.world.zone(z)?.biome))
            .collect()
    }

    /// What a new lamp begins with.
    pub fn first_look(&self) -> Mine {
        let mut m = self.last.clone().unwrap_or_default();
        m.words.clear();
        (m.since, m.hands) = (0, 0);
        m
    }

    /// The lamps of a zone in this character's own world.
    pub fn lamps_in(&self, zone: &str, me: &str, today: u32) -> Vec<Lamp> {
        let mine = self.mine.iter().filter_map(|(k, m)| Some((split(k)?, m)));
        mine.filter(|((z, n), _)| *z == zone && post(z, *n).is_some())
            .map(|((z, n), m)| Lamp {
                post: n,
                design: m.design(),
                keepers: vec![LampKeeper {
                    who: PublicId::default(),
                    name: me.to_owned(),
                    hung: m.hung,
                }],
                asked: Vec::new(),
                since: m.since,
                warmed: passers(z, n, m.since, today).0,
                gone: false,
            })
            .collect()
    }
}

/// Who of the story goes by a lamp when one plays alone: (how many since it was lit, the last of them by id).
pub fn passers(zone: &str, post: u8, since: u32, today: u32) -> (u32, Option<&'static str>) {
    const WHO: [&str; 12] = [
        "pell", "tamsin", "jory", "mott", "dregs", "hask", "fen", "nell", "odile", "bran", "corra",
        "wick",
    ];
    let mut all = 0;
    let mut last = None;
    // (Beyond a year nobody counts by the day.)
    let days = today.saturating_sub(since).min(365);
    for day in since..since + days {
        let h = (zone.bytes().chain([post]).chain(day.to_le_bytes()))
            .fold(0x811c_9dc5u32, |h, b| {
                (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
            });
        let h = h ^ h >> 15;
        all += 1 + h % 3;
        last = Some(WHO[(h / 7) as usize % WHO.len()]);
    }
    (all, last)
}

/// What a shy lamp says for itself while one keeps it company; three of them, always the same at one post.
pub const SHY: [&str; 9] = [
    "It flickers, and steadies. It wasn't sure you meant it.",
    "It was the last of a row. The others went out one by one, and nobody came to say so.",
    "It had a moth once. They got on.",
    "Somebody used to read by it. It knows how the book ends.",
    "It doesn't mind the dark. It minds the quiet.",
    "It burns a little higher when you look away. You look away.",
    "It was told that it was too small for the place. It has been thinking about that.",
    "It remembers every pair of boots. Yours are new.",
    "It leans towards you, as far as a flame can.",
];

/// The `i`-th line of the shy lamp at a post.
pub fn shy(zone: &str, post: u8, i: usize) -> &'static str {
    let h = (zone.bytes().chain([post])).fold(3usize, |h, b| h * 31 % 997 + usize::from(b));
    SHY[(h + i) % SHY.len()]
}

/// Whose lamps a dead post could have been, and what of theirs lies about it ([`coop_sim::lamps::Reason::Named`]).
pub struct Whose {
    pub npc: &'static str,
    /// Three things, told when one looks at them.
    pub left: [&'static str; 3],
}

pub const WHOSE: &[Whose] = &[
    Whose {
        npc: "wick",
        left: [
            "A box of matches. Every one is burnt, and every one is put back.",
            "A stool, worn by somebody who sat down to wait for the dark.",
            "A list of lamps. Each has a name. One is called Gus.",
        ],
    },
    Whose {
        npc: "pell",
        left: [
            "A price tag. The price is crossed out and made friendlier.",
            "Dust that isn't dust. It is off somebody's wings.",
            "A button, in a bag, in a box, tied with good ribbon.",
        ],
    },
    Whose {
        npc: "bran",
        left: [
            "A horseshoe nail, straightened with more care than it was worth.",
            "Iron filings in the grass, in the shape of two large boots.",
            "A pin, the kind that holds something up. It is warm.",
        ],
    },
    Whose {
        npc: "odile",
        left: [
            "A label: \"Somebody's. Keep.\"",
            "A candle end, wrapped in paper and dated.",
            "A key that fits nothing here, with a tag that says so.",
        ],
    },
    Whose {
        npc: "hask",
        left: [
            "A notice, nailed straight, then taken down and folded in four.",
            "A whistle. Somebody stood guard here, on their day off.",
            "Boot marks: twelve one way, twelve back.",
        ],
    },
    Whose {
        npc: "mott",
        left: [
            "A lid. No jar.",
            "A jar. It has no lid, and something has left it.",
            "A note: \"Sorry. Only borrowed. Will bring it back brighter.\"",
        ],
    },
    Whose {
        npc: "fen",
        left: [
            "A strip of clean linen, rolled up tight.",
            "A cup that smells of thistle and honey.",
            "Hearthleaf, planted in a row by somebody patient.",
        ],
    },
    Whose {
        npc: "jory",
        left: [
            "A pack strap, mended four times with four kinds of string.",
            "A sign: \"Shut. Back when I am.\"",
            "Three walnut shells and no pea.",
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::parts::{From, Kind, earned, get, has, known, step};
    use super::*;
    use crate::logic::character::Character;

    #[test]
    fn every_part_has_a_name_of_its_own_and_a_way_to_come_by_it() {
        let mut keys = BTreeSet::new();
        for k in Kind::ALL {
            assert!(!k.parts().is_empty() && k.parts().len() <= 64);
            assert_eq!(
                k.parts()[0].from,
                From::Start,
                "what one doesn't know is the first"
            );
            assert!(k.parts().iter().filter(|p| p.from == From::Start).count() >= 3);
            for p in k.parts() {
                assert!(keys.insert(p.key), "{} twice", p.key);
                assert!(p.name.len() <= 18 && p.about.len() <= 60, "{}", p.key);
                match p.from {
                    From::Skill(s, _) => {
                        assert!(
                            crate::logic::skills::data::skills().skill(s).is_some(),
                            "{s}"
                        )
                    }
                    From::Quest(q) => assert!(crate::logic::quests::data::quest_known(q), "{q}"),
                    From::Boss(b) => {
                        let k = crate::logic::enemy_ai::kind_id(b).expect(b);
                        assert!(crate::logic::enemy_ai::enemy_def(k).is_boss(), "{b}");
                    }
                    From::Lamps(n) => {
                        assert!(n < coop_sim::lamps::posts().values().flatten().count())
                    }
                    _ => {}
                }
                assert!(p.from.hint(&LampSave::default()).len() <= 60, "{}", p.key);
            }
        }
    }

    /// The pictures (`tools/artgen/own_lamps_art.py`) have the same parts in the same order.
    #[test]
    fn every_part_has_its_picture() {
        let at = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../godot/assets/lamps/lamps.json");
        let v: Value = serde_json::from_str(&std::fs::read_to_string(at).unwrap()).unwrap();
        for (list, kind) in [
            ("feet", Kind::Foot),
            ("heads", Kind::Head),
            ("glasses", Kind::Glass),
            ("hung", Kind::Hung),
        ] {
            let all = v[list].as_array().unwrap().iter();
            let drawn: Vec<&str> = all
                .filter_map(|p| p["key"].as_str().or(p.as_str()))
                .collect();
            // (Nothing has no picture.)
            let keys = kind.parts().iter().map(|p| p.key);
            let keys: Vec<&str> = keys.filter(|k| *k != "nothing").collect();
            assert_eq!(drawn, keys);
        }
        let whys = v["whys"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str);
        assert!(whys.eq(coop_sim::lamps::Reason::ALL.iter().map(|r| r.id())));
        let regions = v["regions"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str);
        assert!(regions.eq(Biome::ALL.iter().map(|b| b.id())));
    }

    #[test]
    fn parts_come_by_play_and_one_steps_over_those_one_hasnt_got() {
        let mut c = Character::new("Ada");
        assert!(earned(&c).is_empty());
        assert_eq!(step(&c, Kind::Foot, 2, 1), 0);
        assert_eq!(step(&c, Kind::Foot, 0, -1), 2);
        assert!(!has(&c, Kind::Foot, 3) && !has(&c, Kind::Foot, 200));
        c.lamps.mended.insert("mossgate_walk/1".into());
        c.lamps.mended.insert("nowhere/1".into());
        c.lamps.mended.insert("odd".into());
        assert_eq!(c.lamps.regions(), [Biome::Ruins].into());
        assert_eq!(earned(&c), [(Kind::Foot, 3), (Kind::Glass, 3)]);
        assert_eq!(step(&c, Kind::Foot, 2, 1), 3);
        let odd = LampDesign {
            foot: 99,
            head: 200,
            glass: 7,
            words: "x".into(),
        };
        let d = known(&odd);
        assert_eq!((d.foot, d.head, d.glass), (0, 0, 7));
        assert_eq!(get(Kind::Head, 255).key, "street");
    }

    #[test]
    fn a_save_is_read_entry_by_entry() {
        let mut l = LampSave::default();
        assert!(l.is_empty());
        l.mended.insert(key("hub", 3));
        l.mine.insert(
            key("hub", 3),
            Mine {
                foot: 2,
                words: "Hm.".into(),
                ..Default::default()
            },
        );
        l.last = l.mine.values().next().cloned();
        let text = serde_json::to_string(&l).unwrap();
        assert_eq!(serde_json::from_str::<LampSave>(&text).unwrap(), l);
        let odd = r#"{"mended":["a/1",5],"mine":{"a/1":{"foot":1},"b/1":7},"hands":-1,"new":[]}"#;
        let l: LampSave = serde_json::from_str(odd).unwrap();
        assert_eq!((l.mended.len(), l.mine.len(), l.hands), (1, 1, 0));
        assert_eq!(l.mine["a/1"].foot, 1);
        assert_eq!(split("a/b/300"), None);
    }

    #[test]
    fn people_of_the_story_go_by_while_one_is_away() {
        let (none, last) = passers("hub", 1, 100, 100);
        assert_eq!((none, last), (0, None));
        let (week, last) = passers("hub", 1, 100, 107);
        assert!((7..=21).contains(&week) && last.is_some());
        // The same whenever one looks, and no more than a year of it.
        assert_eq!(passers("hub", 1, 100, 107), (week, last));
        assert!(passers("hub", 1, 100, 108).0 > week);
        assert!(passers("hub", 1, 0, u32::MAX).0 <= 3 * 365);
        let c = crate::logic::quests::data::quests();
        for w in WHOSE {
            assert!(c.npcs.contains_key(w.npc), "{}", w.npc);
            assert!(w.left.iter().all(|l| l.len() <= 80));
        }
    }
}
