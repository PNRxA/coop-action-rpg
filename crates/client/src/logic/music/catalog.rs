//! The instruments: numbers are saved and sent, so never reused or reordered. Where each comes
//! from, and where the written tunes are found, is `godot/data/music.json`; the samples are
//! `assets/audio/instruments/manifest.json`; the held sprites and poses
//! `assets/instruments/instruments.json`.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

use super::scale::ROW;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Instrument {
    Lute = 1,
    Whistle = 2,
    Fiddle = 3,
    Bars = 4,
    Bellows = 5,
    Drum = 6,
}

impl Instrument {
    pub const ALL: [Instrument; 6] = [
        Instrument::Lute,
        Instrument::Whistle,
        Instrument::Fiddle,
        Instrument::Bars,
        Instrument::Bellows,
        Instrument::Drum,
    ];

    pub const fn num(self) -> u8 {
        self as u8
    }

    pub fn from_num(n: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|i| i.num() == n)
    }

    pub const fn key(self) -> &'static str {
        match self {
            Instrument::Lute => "lute",
            Instrument::Whistle => "whistle",
            Instrument::Fiddle => "fiddle",
            Instrument::Bars => "bars",
            Instrument::Bellows => "bellows",
            Instrument::Drum => "drum",
        }
    }

    pub fn from_key(k: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|i| i.key() == k)
    }

    pub const fn name(self) -> &'static str {
        match self {
            Instrument::Lute => "Wicklute",
            Instrument::Whistle => "Reed Whistle",
            Instrument::Fiddle => "Moth Fiddle",
            Instrument::Bars => "Glowbars",
            Instrument::Bellows => "Bellowbox",
            Instrument::Drum => "Hearth Drum",
        }
    }

    /// Place in `ALL` (rows of the art, cells of the icons).
    pub fn index(self) -> usize {
        usize::from(self.num() - 1)
    }

    /// Sounds for as long as the key is held.
    pub const fn sustains(self) -> bool {
        matches!(
            self,
            Instrument::Whistle | Instrument::Fiddle | Instrument::Bellows
        )
    }
}

// -- samples --------------------------------------------------------------------------------------

/// `assets/audio/instruments/manifest.json`.
#[derive(Debug, Clone, Deserialize)]
pub struct SampleManifest {
    pub instruments: BTreeMap<String, SampleSet>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SampleSet {
    /// MIDI number of the lowest C (0 for a drum).
    pub base: u8,
    #[serde(default)]
    pub gain_db: f32,
    /// A held note fades this long after its key is up.
    #[serde(default)]
    pub release_ms: f32,
    pub samples: Vec<SampleFile>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SampleFile {
    pub midi: u8,
    pub path: String,
}

pub const SAMPLES_EMBEDDED: &str =
    include_str!("../../../../../godot/assets/audio/instruments/manifest.json");

pub fn samples() -> &'static SampleManifest {
    static M: OnceLock<SampleManifest> = OnceLock::new();
    M.get_or_init(|| serde_json::from_str(SAMPLES_EMBEDDED).expect("instrument samples"))
}

impl SampleSet {
    /// The recording to play `note` from (index), and how much faster (1 = as it is).
    pub fn pick(&self, drum: bool, note: u8) -> Option<(usize, f32)> {
        if drum {
            let stroke = note % ROW;
            let i = self.samples.iter().position(|s| s.midi == stroke)?;
            return Some((i, 1.0));
        }
        let want = i32::from(self.base) + i32::from(note);
        let (i, s) = self
            .samples
            .iter()
            .enumerate()
            .min_by_key(|(_, s)| (i32::from(s.midi) - want).abs())?;
        let semitones = want - i32::from(s.midi);
        Some((i, 2f32.powf(semitones as f32 / 12.0)))
    }
}

// -- where things come from -----------------------------------------------------------------------

#[derive(Debug, Clone, Deserialize)]
pub struct Sources {
    /// Per instrument key.
    pub instruments: BTreeMap<String, Source>,
    /// Per tune id.
    pub sheets: BTreeMap<String, Source>,
}

/// How an instrument or a sheet comes to a player.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Source {
    /// Jory's pack, for coins.
    Shelf { price: u32 },
    /// Comes with a quest: when it is done, or (`start`) as soon as it begins.
    Quest {
        quest: String,
        #[serde(default)]
        start: bool,
    },
    /// Lies somewhere in the world (tiles).
    Found { zone: String, x: i32, y: i32 },
    /// In one of Halfpace's caches (`logic/charts/gifts.rs`, by the tune's id).
    Chart,
}

/// What the save says has come to this character and it doesn't have yet: instruments and sheets
/// of quests. Given at once; returns their names.
pub fn claim_earned(c: &mut crate::logic::character::Character) -> Vec<String> {
    let due = |k: &str, s: &Source, c: &crate::logic::character::Character| match s {
        Source::Chart => c.charts.had.contains(k),
        Source::Quest { quest, start } => {
            c.quests.is_done(quest) || *start && c.quests.is_active(quest)
        }
        _ => false,
    };
    let mut got = Vec::new();
    for (k, src) in &sources().instruments {
        if let Some(i) = Instrument::from_key(k)
            && !c.music.has(i)
            && due(k, src, c)
            && c.music.give(i)
        {
            got.push(i.name().to_owned());
        }
    }
    for (k, src) in &sources().sheets {
        if !c.music.sheets.contains(k) && due(k, src, c) && c.music.give_sheet(k) {
            let name = super::tunes::by_id(k).map_or(k.as_str(), |t| &t.name);
            got.push(format!("the sheet of {name}"));
        }
    }
    got
}

/// Something of Jory's pack.
#[derive(Debug, Clone, Copy)]
pub enum Ware {
    Instrument(Instrument),
    Sheet(&'static super::tunes::Tune),
}

impl PartialEq for Ware {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Ware::Instrument(a), Ware::Instrument(b)) => a == b,
            (Ware::Sheet(a), Ware::Sheet(b)) => a.id == b.id,
            _ => false,
        }
    }
}

impl Ware {
    pub fn owned(self, m: &super::MusicSave) -> bool {
        match self {
            Ware::Instrument(i) => m.has(i),
            Ware::Sheet(t) => m.sheets.contains(&t.id),
        }
    }
}

/// What Jory sells and for how much: instruments, then sheets, the cheapest first.
pub fn shelf() -> Vec<(Ware, u32)> {
    let s = sources();
    let price = |src: &Source| match src {
        Source::Shelf { price } => Some(*price),
        _ => None,
    };
    let inst = s
        .instruments
        .iter()
        .filter_map(|(k, src)| Some((Ware::Instrument(Instrument::from_key(k)?), price(src)?)));
    let sheets = s
        .sheets
        .iter()
        .filter_map(|(k, src)| Some((Ware::Sheet(super::tunes::by_id(k)?), price(src)?)));
    let mut v: Vec<(Ware, u32)> = inst.chain(sheets).collect();
    v.sort_by_key(|(w, p)| (matches!(w, Ware::Sheet(_)), *p));
    v
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuyError {
    NotForSale,
    Owned,
    /// So many coins short.
    Short(u32),
}

/// Buys `ware` from Jory; returns the price paid. Nothing changes when it can't be had.
pub fn buy(ware: Ware, music: &mut super::MusicSave, coins: &mut u32) -> Result<u32, BuyError> {
    let price = shelf()
        .into_iter()
        .find(|(w, _)| *w == ware)
        .ok_or(BuyError::NotForSale)?
        .1;
    if ware.owned(music) {
        return Err(BuyError::Owned);
    }
    if *coins < price {
        return Err(BuyError::Short(price - *coins));
    }
    let given = match ware {
        Ware::Instrument(i) => music.give(i),
        Ware::Sheet(t) => music.give_sheet(&t.id),
    };
    if !given {
        return Err(BuyError::NotForSale);
    }
    *coins -= price;
    Ok(price)
}

pub const SOURCES_EMBEDDED: &str = include_str!("../../../../../godot/data/music.json");

pub fn sources() -> &'static Sources {
    static S: OnceLock<Sources> = OnceLock::new();
    S.get_or_init(|| serde_json::from_str(SOURCES_EMBEDDED).expect("music sources"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::music::scale::NOTES;

    #[test]
    fn numbers_and_keys_round_trip() {
        for i in Instrument::ALL {
            assert_eq!(Instrument::from_num(i.num()), Some(i));
            assert_eq!(Instrument::from_key(i.key()), Some(i));
        }
        assert_eq!(Instrument::from_num(0), None);
        assert_eq!(Instrument::from_num(200), None);
    }

    #[test]
    fn every_note_has_a_recording_close_by() {
        for i in Instrument::ALL {
            let set = &samples().instruments[i.key()];
            let drum = i == Instrument::Drum;
            for n in 0..NOTES {
                let (k, rate) = set.pick(drum, n).unwrap();
                assert!(k < set.samples.len());
                // At most two semitones within the range people play (the last keys may stretch).
                let most: f32 = if n <= 38 { 2.0 } else { 5.0 };
                assert!(
                    rate.log2().abs() * 12.0 <= most + 0.01,
                    "{} {n}: x{rate}",
                    i.key()
                );
                if !drum {
                    let hz = f64::from(set.samples[k].midi) + f64::from(rate.log2()) * 12.0;
                    assert!((hz - f64::from(set.base) - f64::from(n)).abs() < 1e-4);
                }
            }
        }
    }

    #[test]
    fn jory_gives_nothing_away_and_loses_nothing() {
        let shelf = shelf();
        assert!(shelf.len() >= 2);
        for (w, price) in shelf {
            let (mut m, mut coins) = (crate::logic::music::MusicSave::default(), price - 1);
            assert_eq!(buy(w, &mut m, &mut coins), Err(BuyError::Short(1)));
            assert!(!w.owned(&m) && coins == price - 1);
            coins = price + 7;
            assert_eq!(buy(w, &mut m, &mut coins), Ok(price));
            assert!(w.owned(&m) && coins == 7);
            coins = 5000;
            assert_eq!(buy(w, &mut m, &mut coins), Err(BuyError::Owned));
            assert_eq!(coins, 5000);
        }
        // What comes with a quest is not for sale.
        let (mut m, mut coins) = (crate::logic::music::MusicSave::default(), 5000);
        for w in [
            Ware::Instrument(Instrument::Whistle),
            Ware::Sheet(crate::logic::music::tunes::by_id("wick_trims_the_flame").unwrap()),
        ] {
            assert_eq!(buy(w, &mut m, &mut coins), Err(BuyError::NotForSale));
        }
        assert_eq!((m, coins), (Default::default(), 5000));
    }

    #[test]
    fn quest_music_is_given_once() {
        let mut c = crate::logic::character::Character::new("Ann");
        assert!(claim_earned(&mut c).is_empty());
        for (_, src) in sources().instruments.iter().chain(&sources().sheets) {
            if let Source::Quest { quest, .. } = src {
                c.quests.done.insert(quest.clone());
            }
        }
        assert!(claim_earned(&mut c).contains(&"Reed Whistle".to_owned()));
        assert!(claim_earned(&mut c).is_empty());
    }

    #[test]
    fn everything_can_be_come_by() {
        let s = sources();
        for i in Instrument::ALL {
            assert!(s.instruments.contains_key(i.key()), "{}", i.key());
        }
        for t in crate::logic::music::tunes::tunes() {
            assert!(s.sheets.contains_key(&t.id), "{}", t.id);
        }
        for (k, src) in s.instruments.iter().chain(&s.sheets) {
            match src {
                Source::Shelf { price } => assert!((10..=2000).contains(price), "{k}"),
                Source::Quest { quest, .. } => {
                    assert!(
                        crate::logic::quests::data::quest_known(quest),
                        "{k}: {quest}"
                    );
                }
                // (That it can be reached: `logic::reach`.)
                Source::Chart => {
                    assert!(crate::logic::charts::gifts::GIFTS.iter().any(|g| g.0 == k))
                }
                Source::Found { zone, x, y } => assert!(!zone.is_empty() && *x > 0 && *y > 0),
            }
        }
        assert_eq!(s.sheets.len(), crate::logic::music::tunes::tunes().len());
    }
}
