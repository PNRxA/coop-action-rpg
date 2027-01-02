//! The lamps that burn in a world, and who may do what with them: plain rules without clocks or disks. The server holds
//! one book for each world (`Core::lamps`), a game played alone makes its own from the character.

use std::collections::BTreeMap;

use coop_protocol::{
    LAMP_MAX_ASKED, LAMP_MAX_KEEPERS, LAMP_MAX_WORDS, Lamp, LampAct, LampDesign, LampKeeper,
    LampLine, LampNo, MAX_NAME_LEN, PublicId,
};
use serde::{Deserialize, Serialize};

use super::posts_in;

/// A lamp burns for good. But if nobody of its keepers has been in the world for so many days, whoever mends its post anew
/// may build their own there; if they all only ever looked in (within one day), after fewer.
pub const AWAY: u32 = 60;
pub const AWAY_STRANGERS: u32 = 7;
/// Whom a lamp remembers of a day: as many can be counted in one.
pub const MOST_A_DAY: usize = 200;
/// Numbers of parts there may ever be (what a game doesn't know it shows as the first of its kind).
pub const MOST_PARTS: u8 = 64;

/// How long ago a player was here last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seen {
    pub days_ago: u32,
    /// All their visits lay within a day.
    pub looked_in: bool,
}

/// Who asks.
#[derive(Debug, Clone, Copy)]
pub struct Who<'a> {
    pub id: PublicId,
    pub name: &'a str,
    /// They founded the world.
    pub founder: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Burning {
    pub lamp: Lamp,
    /// The day of the last count, and who has been counted on it.
    pub day: u32,
    pub today: Vec<PublicId>,
}

/// By zone. No empty lists.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(transparent)]
pub struct Book {
    pub zones: BTreeMap<String, Vec<Burning>>,
}

/// Lamp by lamp: one that can't be read costs the world's record nothing else. (Only ever read from JSON.)
impl<'de> Deserialize<'de> for Book {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = serde_json::Value::deserialize(d)?;
        let mut book = Book::default();
        for (zone, list) in v.as_object().into_iter().flatten() {
            let list = list.as_array().into_iter().flatten();
            let sound = list.filter_map(|l| Burning::deserialize(l).ok());
            book.zones.insert(zone.clone(), sound.collect());
        }
        book.tame();
        Ok(book)
    }
}

/// Words as they may stand on a lamp: what the guest book lets through (printable ASCII, the game's font), cut to length.
pub fn clean_words(raw: &str) -> String {
    clean(raw, LAMP_MAX_WORDS)
}

fn clean(raw: &str, most: usize) -> String {
    let mut out = String::new();
    for ch in raw.chars().take(4 * most) {
        let c = match ch {
            '\n' | '\r' | '\t' => ' ',
            c if c.is_control() => continue,
            '\u{00ad}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2069}'
            | '\u{feff}' => continue,
            c if c.is_ascii_graphic() || c == ' ' => c,
            _ => '?',
        };
        if c == ' ' && (out.is_empty() || out.ends_with(' ')) {
            continue;
        }
        if out.len() >= most {
            break;
        }
        out.push(c);
    }
    out.truncate(out.trim_end().len());
    out
}

pub fn clean_design(d: &mut LampDesign) {
    for part in [&mut d.foot, &mut d.head, &mut d.glass] {
        *part = if *part < MOST_PARTS { *part } else { 0 };
    }
    d.words = clean_words(&d.words);
}

/// A lamp as it may come from a server or a file. `None`: it is none.
pub fn tame(mut l: Lamp) -> Option<Lamp> {
    clean_design(&mut l.design);
    l.keepers.truncate(LAMP_MAX_KEEPERS);
    l.asked.truncate(LAMP_MAX_ASKED);
    for k in &mut l.keepers {
        k.name = clean(&k.name, MAX_NAME_LEN);
        k.hung = if k.hung < MOST_PARTS { k.hung } else { 0 };
    }
    (!l.keepers.is_empty()).then_some(l)
}

/// The lamps of a zone as they may come from a server: one a post, and only at posts there are.
pub fn tame_all(zone: &str, lamps: &mut Vec<Lamp>) {
    let old = std::mem::take(lamps);
    for l in old.into_iter().take(super::MOST_POSTS).filter_map(tame) {
        let post = posts_in(zone).iter().any(|p| p.id == l.post);
        if post && lamps.iter().all(|o| o.post != l.post) {
            lamps.push(l);
        }
    }
}

impl Burning {
    fn keeper(&mut self, who: PublicId) -> Option<&mut LampKeeper> {
        self.lamp.keepers.iter_mut().find(|k| k.who == who)
    }

    fn is_first(&self, who: PublicId) -> bool {
        self.lamp.keepers.first().is_some_and(|k| k.who == who)
    }

    /// Nobody of its keepers has been here for long.
    fn gives_way(&self, seen: impl Fn(PublicId) -> Option<Seen>) -> bool {
        self.lamp.keepers.iter().all(|k| {
            // (Whom the world has forgotten was away longest.)
            seen(k.who)
                .is_none_or(|s| s.days_ago >= if s.looked_in { AWAY_STRANGERS } else { AWAY })
        })
    }
}

impl Book {
    pub fn is_empty(&self) -> bool {
        self.zones.is_empty()
    }

    /// The lamps of one zone, to try something on ([`Self::set`]).
    pub fn only(&self, zone: &str) -> Book {
        let here = self.zones.get(zone).cloned();
        let zones = here.map(|l| (zone.to_owned(), l)).into_iter().collect();
        Book { zones }
    }

    /// What became of [`Self::only`].
    pub fn set(&mut self, zone: &str, mut only: Book) {
        match only.zones.remove(zone) {
            Some(l) => self.zones.insert(zone.to_owned(), l),
            None => self.zones.remove(zone),
        };
    }

    /// The lamps of a zone as whoever comes in is told of them.
    pub fn lamps_in(&self, zone: &str, seen: impl Fn(PublicId) -> Option<Seen>) -> Vec<Lamp> {
        let here = self.zones.get(zone).into_iter().flatten();
        let told = |b: &Burning| Lamp {
            gone: b.gives_way(&seen),
            ..b.lamp.clone()
        };
        here.map(told).collect()
    }

    pub fn lamp(&self, zone: &str, post: u8) -> Option<&Lamp> {
        let here = self.zones.get(zone)?;
        here.iter().find(|b| b.lamp.post == post).map(|b| &b.lamp)
    }

    pub fn lines_of(&self, who: PublicId) -> Vec<LampLine> {
        let all = (self.zones.iter()).flat_map(|(z, l)| l.iter().map(move |b| (z, b)));
        all.filter_map(|(zone, b)| {
            let i = b.lamp.keepers.iter().position(|k| k.who == who)?;
            Some(LampLine {
                zone: zone.clone(),
                post: b.lamp.post,
                warmed: b.lamp.warmed,
                first: i == 0,
            })
        })
        .collect()
    }

    /// Does what `who` asks for at a post of `zone`, on `day`. `Err`: nothing has changed. What stands there then is
    /// [`Self::lamp`].
    pub fn act(
        &mut self,
        (zone, post): (&str, u8),
        who: Who,
        act: LampAct,
        day: u32,
        seen: impl Fn(PublicId) -> Option<Seen>,
    ) -> Result<(), LampNo> {
        if who.id == PublicId::default() {
            return Err(LampNo::Nobody);
        }
        if posts_in(zone).iter().all(|p| p.id != post) {
            return Err(LampNo::Nothing);
        }
        let name = || clean(who.name, MAX_NAME_LEN);
        let act = match act {
            LampAct::Bring { .. } if !who.founder => return Err(LampNo::NotYours),
            LampAct::Bring { design, hung } => LampAct::Light {
                design,
                hung,
                with: Vec::new(),
            },
            act => act,
        };
        if let LampAct::Light {
            mut design,
            hung,
            with,
        } = act
        {
            let here = self.zones.get(zone).map_or(&[][..], Vec::as_slice);
            if let Some(b) = here.iter().find(|b| b.lamp.post == post)
                && !b.gives_way(&seen)
            {
                return Err(LampNo::Taken);
            }
            // (In their own world they may have as many as there are posts.)
            if !who.founder && (here.iter()).any(|b| b.lamp.post != post && b.is_first(who.id)) {
                return Err(LampNo::OneEach);
            }
            clean_design(&mut design);
            let mut asked: Vec<PublicId> = Vec::new();
            for w in with {
                if w != who.id && w != PublicId::default() && !asked.contains(&w) {
                    asked.push(w);
                }
            }
            asked.truncate(LAMP_MAX_KEEPERS - 1);
            let first = LampKeeper {
                who: who.id,
                name: name(),
                hung: if hung < MOST_PARTS { hung } else { 0 },
            };
            let here = self.zones.entry(zone.to_owned()).or_default();
            here.retain(|b| b.lamp.post != post);
            here.push(Burning {
                lamp: Lamp {
                    post,
                    design,
                    keepers: vec![first],
                    asked,
                    since: day,
                    warmed: 0,
                    gone: false,
                },
                ..Default::default()
            });
            return Ok(());
        }
        let here = self.zones.get_mut(zone).ok_or(LampNo::Nothing)?;
        let at = (here.iter().position(|b| b.lamp.post == post)).ok_or(LampNo::Nothing)?;
        let b = &mut here[at];
        let first = b.is_first(who.id);
        if let Some(k) = b.keeper(who.id) {
            k.name = name();
        }
        match act {
            LampAct::Light { .. } | LampAct::Bring { .. } => unreachable!("above"),
            LampAct::Dress(mut d) => {
                if !first {
                    return Err(LampNo::NotYours);
                }
                clean_design(&mut d);
                b.lamp.design = d;
            }
            LampAct::Hang(hung) => {
                let hung = if hung < MOST_PARTS { hung } else { 0 };
                if let Some(k) = b.keeper(who.id) {
                    k.hung = hung;
                } else if !b.lamp.asked.contains(&who.id) {
                    return Err(LampNo::NotYours);
                } else if b.lamp.keepers.len() >= LAMP_MAX_KEEPERS {
                    return Err(LampNo::Full);
                } else {
                    b.lamp.asked.retain(|a| *a != who.id);
                    b.lamp.keepers.push(LampKeeper {
                        who: who.id,
                        name: name(),
                        hung,
                    });
                }
            }
            LampAct::Ask(whom) => {
                if b.keeper(who.id).is_none() {
                    return Err(LampNo::NotYours);
                }
                let l = &mut b.lamp;
                let known = l.keepers.iter().any(|k| k.who == whom) || l.asked.contains(&whom);
                if whom == PublicId::default() || known {
                    return Ok(());
                }
                if l.keepers.len() >= LAMP_MAX_KEEPERS {
                    return Err(LampNo::Full);
                }
                // (Who was asked first and never came gives way.)
                if l.asked.len() >= LAMP_MAX_ASKED {
                    l.asked.remove(0);
                }
                l.asked.push(whom);
            }
            LampAct::Leave => {
                if b.keeper(who.id).is_none() {
                    return Err(LampNo::NotYours);
                }
                b.lamp.keepers.retain(|k| k.who != who.id);
                if b.lamp.keepers.is_empty() {
                    here.remove(at);
                }
            }
            LampAct::TakeDown => {
                if !first && !who.founder {
                    return Err(LampNo::NotYours);
                }
                here.remove(at);
            }
            LampAct::Warm => {
                // (Their own hands don't count.)
                if b.keeper(who.id).is_some() {
                    return Err(LampNo::Again);
                }
                if b.day != day {
                    b.day = day;
                    b.today.clear();
                }
                if b.today.contains(&who.id) || b.today.len() >= MOST_A_DAY {
                    return Err(LampNo::Again);
                }
                b.today.push(who.id);
                b.lamp.warmed = b.lamp.warmed.saturating_add(1);
            }
        }
        if here.is_empty() {
            self.zones.remove(zone);
        }
        Ok(())
    }

    /// As it may come from a disk.
    fn tame(&mut self) {
        for list in self.zones.values_mut() {
            let mut seen = Vec::new();
            list.retain_mut(|b| {
                let Some(l) = tame(std::mem::take(&mut b.lamp)) else {
                    return false;
                };
                // (A post this build doesn't know keeps its lamp: another build may.)
                let one = !seen.contains(&l.post);
                seen.push(l.post);
                b.lamp = l;
                b.today.truncate(MOST_A_DAY);
                one
            });
            list.truncate(4 * super::MOST_POSTS);
        }
        self.zones.retain(|_, l| !l.is_empty());
    }
}

#[cfg(test)]
mod tests {
    use super::super::posts;
    use super::*;

    const DAY: u32 = 20_000;

    fn here(_: PublicId) -> Option<Seen> {
        Some(Seen {
            days_ago: 0,
            looked_in: false,
        })
    }

    fn who(id: u64) -> Who<'static> {
        Who {
            id: PublicId(id),
            name: "Ada",
            founder: id == 1,
        }
    }

    fn light(with: &[u64]) -> LampAct {
        LampAct::Light {
            design: LampDesign {
                foot: 2,
                head: 250,
                glass: 1,
                words: "  Mind the\u{202e}\n third plank. \u{1F525}".into(),
            },
            hung: 3,
            with: with.iter().map(|w| PublicId(*w)).collect(),
        }
    }

    /// A zone with two posts or more.
    fn two() -> (&'static str, u8, u8) {
        let (z, p) = posts().iter().find(|(_, p)| p.len() >= 2).unwrap();
        (z, p[0].id, p[1].id)
    }

    #[test]
    fn a_lamp_is_built_shared_and_taken_down() {
        let (z, a, c) = two();
        let mut b = Book::default();
        b.act((z, a), who(2), light(&[2, 3, 3, 0, 4, 5, 6]), DAY, here)
            .unwrap();
        let l = b.lamp(z, a).unwrap();
        assert_eq!(l.design.words, "Mind the third plank. ?");
        assert_eq!((l.design.head, l.since, l.warmed), (0, DAY, 0));
        assert_eq!(l.asked, [PublicId(3), PublicId(4), PublicId(5)]);
        // One lamp at a post, one of each player in a zone.
        assert_eq!(
            b.act((z, a), who(3), light(&[]), DAY, here),
            Err(LampNo::Taken)
        );
        assert_eq!(
            b.act((z, c), who(2), light(&[]), DAY, here),
            Err(LampNo::OneEach)
        );
        // Who was asked shares it; who wasn't doesn't.
        assert_eq!(
            b.act((z, a), who(7), LampAct::Hang(1), DAY, here),
            Err(LampNo::NotYours)
        );
        for i in [3, 4, 5] {
            b.act((z, a), who(i), LampAct::Hang(i as u8), DAY, here)
                .unwrap();
        }
        assert_eq!(b.lamp(z, a).unwrap().keepers.len(), LAMP_MAX_KEEPERS);
        assert_eq!(
            b.act((z, a), who(3), LampAct::Ask(PublicId(9)), DAY, here),
            Err(LampNo::Full)
        );
        assert_eq!(
            b.act(
                (z, a),
                who(3),
                LampAct::Dress(LampDesign::default()),
                DAY,
                here
            ),
            Err(LampNo::NotYours)
        );
        assert_eq!(b.lines_of(PublicId(3)).len(), 1);
        // Its first keeper goes: the next one has it. A stranger can't take it down, the founder can.
        b.act((z, a), who(2), LampAct::Leave, DAY, here).unwrap();
        b.act(
            (z, a),
            who(3),
            LampAct::Dress(LampDesign::default()),
            DAY,
            here,
        )
        .unwrap();
        assert_eq!(
            b.act((z, a), who(4), LampAct::TakeDown, DAY, here),
            Err(LampNo::NotYours)
        );
        b.act((z, a), who(1), LampAct::TakeDown, DAY, here).unwrap();
        assert!(b.is_empty());
        assert_eq!(
            b.act((z, a), who(2), LampAct::Warm, DAY, here),
            Err(LampNo::Nothing)
        );
        assert_eq!(
            b.act((z, 99), who(2), light(&[]), DAY, here),
            Err(LampNo::Nothing)
        );
        assert_eq!(
            b.act((z, a), who(0), light(&[]), DAY, here),
            Err(LampNo::Nobody)
        );
    }

    #[test]
    fn the_founder_brings_their_lamps_along_and_nobody_else_does() {
        let (z, a, c) = two();
        let bring = || LampAct::Bring {
            design: LampDesign::default(),
            hung: 2,
        };
        let mut b = Book::default();
        assert_eq!(
            b.act((z, a), who(2), bring(), DAY, here),
            Err(LampNo::NotYours)
        );
        b.act((z, a), who(1), bring(), DAY, here).unwrap();
        b.act((z, c), who(1), bring(), DAY, here).unwrap();
        assert_eq!(b.lines_of(PublicId(1)).len(), 2);
        assert_eq!(
            b.act((z, a), who(1), bring(), DAY, here),
            Err(LampNo::Taken)
        );
    }

    #[test]
    fn hands_are_counted_once_a_day_and_not_ones_own() {
        let (z, a, _) = two();
        let mut b = Book::default();
        b.act((z, a), who(2), light(&[]), DAY, here).unwrap();
        assert_eq!(
            b.act((z, a), who(2), LampAct::Warm, DAY, here),
            Err(LampNo::Again)
        );
        b.act((z, a), who(3), LampAct::Warm, DAY, here).unwrap();
        assert_eq!(
            b.act((z, a), who(3), LampAct::Warm, DAY, here),
            Err(LampNo::Again)
        );
        b.act((z, a), who(3), LampAct::Warm, DAY + 1, here).unwrap();
        assert_eq!(b.lines_of(PublicId(2))[0].warmed, 2);
        for i in 0..1000 {
            let _ = b.act((z, a), who(100 + i), LampAct::Warm, DAY + 2, here);
        }
        assert_eq!(b.lamp(z, a).unwrap().warmed, 2 + MOST_A_DAY as u32);
    }

    #[test]
    fn a_lamp_gives_way_only_when_all_its_keepers_have_been_gone_for_long() {
        let (z, a, _) = two();
        let try_it = |ago: [(u32, bool); 2]| {
            let mut b = Book::default();
            b.act((z, a), who(2), light(&[3]), DAY, here).unwrap();
            b.act((z, a), who(3), LampAct::Hang(1), DAY, here).unwrap();
            let seen = |p: PublicId| {
                let (days_ago, looked_in) = *ago.get(p.0 as usize - 2)?;
                Some(Seen {
                    days_ago,
                    looked_in,
                })
            };
            b.act((z, a), who(4), light(&[]), DAY + 90, seen).is_ok()
        };
        assert!(!try_it([(59, false), (400, false)]));
        assert!(try_it([(60, false), (60, false)]));
        assert!(!try_it([(8, true), (8, false)]));
        assert!(try_it([(8, true), (7, true)]));
        // Nobody knows them any more.
        let mut b = Book::default();
        b.act((z, a), who(2), light(&[]), DAY, here).unwrap();
        assert!(!b.lamps_in(z, here)[0].gone && b.lamps_in(z, |_| None)[0].gone);
        b.act((z, a), who(4), light(&[]), DAY, |_| None).unwrap();
        assert_eq!(b.lamp(z, a).unwrap().keepers[0].who, PublicId(4));
    }

    #[test]
    fn odd_lamps_from_outside_are_tamed() {
        let (z, a, _) = two();
        let k = LampKeeper {
            who: PublicId(1),
            name: "A\u{0}\u{200b}\u{e9}".repeat(40),
            hung: 255,
        };
        let odd = Lamp {
            post: a,
            design: LampDesign {
                foot: 255,
                head: 64,
                glass: 200,
                words: "x ".repeat(5000),
            },
            keepers: vec![k; 50],
            asked: vec![PublicId(3); 5000],
            ..Default::default()
        };
        let nowhere = Lamp {
            post: 77,
            ..odd.clone()
        };
        let mut all = vec![Lamp::default(), nowhere, odd.clone(), odd];
        tame_all(z, &mut all);
        assert_eq!(all.len(), 1);
        let l = &all[0];
        assert!(l.design.words.len() <= LAMP_MAX_WORDS && l.keepers.len() == LAMP_MAX_KEEPERS);
        assert!(l.keepers[0].name.len() <= MAX_NAME_LEN && l.keepers[0].hung == 0);
        assert_eq!(
            (l.design.foot, l.design.head, l.asked.len()),
            (0, 0, LAMP_MAX_ASKED)
        );
    }

    #[test]
    fn a_book_reads_back_and_an_odd_one_is_no_trouble() {
        let (z, a, _) = two();
        let mut b = Book::default();
        b.act((z, a), who(2), light(&[3]), DAY, here).unwrap();
        let text = serde_json::to_string(&b).unwrap();
        assert_eq!(serde_json::from_str::<Book>(&text).unwrap(), b);
        for odd in [
            r#"{"x":[{"lamp":{"post":1}}, 7, {"lamp":"new"}],"y":[],"later":[{"new":1}]}"#,
            "[]",
            "null",
            r#"{"x":5}"#,
        ] {
            assert!(
                serde_json::from_str::<Book>(odd).unwrap().is_empty(),
                "{odd}"
            );
        }
    }
}
