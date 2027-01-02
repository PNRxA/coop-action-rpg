//! What the Dead Mile pays (docs/LAMP_CART.md, "What it pays"): once for each journey, in full once a day, and by the way made when it
//! was lost. Pure rules, unit-tested; handed out in `nodes/game/haul_pay.rs`. The journey itself is `coop_sim::haul`.

use std::collections::BTreeSet;

use coop_sim::haul::run::Outcome;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Journeys remembered as settled.
const SETTLED_KEPT: usize = 24;
/// Whoever was there for so long, or for a third of it, took part (s).
const PRESENT: f32 = 60.0;

/// The day's first journey, for each level of the road; what another one on the same day is of that; what a lost one is at most.
const COINS: f32 = 40.0;
const XP: f32 = 340.0;
const AGAIN: f32 = 1.0 / 6.0;
const LOST: f32 = 0.5;
const ROLLS: u32 = 3;
const SEALS: u32 = 6;
/// What each waylamp that burns adds, and how many count.
const LAMP: f32 = 0.05;
const LAMPS: u32 = 5;

/// Things of its own, in the order they come: one with the first journey of each day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gift {
    /// *Patience's Lamp*, for the lodging; with it the title.
    Lamp,
    /// The dye *Lamp Oil*.
    Dye,
    /// *Patience's Bell*, for the lodging.
    Bell,
}

/// The title that comes with the first of them.
pub const TITLE: &str = "lamp_carter";
pub const DYE: &str = "lamp_oil";
/// The flag of whoever has been to Mile's End (Hob speaks of it).
pub const LIT: &str = "mile_lit";

impl Gift {
    pub const ALL: [Gift; 3] = [Gift::Lamp, Gift::Dye, Gift::Bell];

    /// Its name in the sources of the furnishings.
    pub const fn id(self) -> &'static str {
        match self {
            Gift::Lamp => "lamp",
            Gift::Dye => "dye",
            Gift::Bell => "bell",
        }
    }

    pub fn from_id(id: &str) -> Option<Gift> {
        Gift::ALL.into_iter().find(|g| g.id() == id)
    }

    /// The key of the furnishing it is.
    pub const fn furnishing(self) -> Option<&'static str> {
        match self {
            Gift::Lamp => Some("patience_lamp"),
            Gift::Dye => None,
            Gift::Bell => Some("patience_bell"),
        }
    }

    pub fn describe(self) -> String {
        if let Some(key) = self.furnishing() {
            let f = super::lodging::catalog::catalog().get(key);
            return format!("For your lodging: {}", f.map_or(key, |f| f.name.as_str()));
        }
        "Dye: Lamp Oil".to_owned()
    }
}

/// Where title `id` comes from, if from here (the compendium's list of titles).
pub fn title_from(id: &str) -> Option<String> {
    (id == TITLE).then(|| "bringing Patience to Mile's End".to_owned())
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pay {
    pub coins: u32,
    /// Skill XP of a flat source, like a trial's.
    pub xp: u32,
    pub loot_rolls: u32,
    pub seals: u32,
    pub gift: Option<Gift>,
    pub first_today: bool,
    pub level: u16,
}

/// What a character has had of it (`Character::haul`).
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct HaulSave {
    /// Journeys that came to Mile's End.
    pub done: u32,
    /// The day of the last first journey that was paid.
    pub day: Option<u32>,
    /// Roads that are settled, the newest last.
    pub settled: Vec<String>,
    pub had: BTreeSet<Gift>,
    /// Waylamps that burned at the end of a journey, all in all.
    pub lamps: u32,
}

/// An older game drops `Character::haul`, and a title and a dye that it doesn't know. But every game keeps the account's `milestones` and what the
/// lodging has been given: so the gifts are noted there, and come back from there. What can get lost is today's pay and the counts.
pub fn keeps(a: &mut super::account::Account, c: &mut super::character::Character) {
    for g in Gift::ALL {
        let note = format!("haul/{}", g.id());
        let known = match g.furnishing() {
            Some(key) => c.lodging.claimed.contains(key),
            None => a.milestones.contains(&note),
        };
        if known {
            c.haul.had.insert(g);
        }
        if g != Gift::Bell && c.haul.had.contains(&g) {
            a.milestones.insert(note);
        }
    }
    if a.milestones.contains("haul/lamp") {
        a.titles.insert(TITLE.to_owned());
    }
    if a.milestones.contains("haul/dye") {
        a.dyes.insert(DYE.to_owned());
    }
}

/// Field by field: one that can't be read, or a gift of a newer game, costs nothing else.
impl<'de> Deserialize<'de> for HaulSave {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        fn get<T: serde::de::DeserializeOwned + Default>(v: &Value) -> T {
            T::deserialize(v).unwrap_or_default()
        }
        fn list<T: serde::de::DeserializeOwned>(v: &Value) -> Vec<T> {
            let all = v.as_array().into_iter().flatten();
            all.filter_map(|x| T::deserialize(x).ok()).collect()
        }
        let v = Value::deserialize(d)?;
        Ok(Self {
            done: get(&v["done"]),
            day: get(&v["day"]),
            settled: list(&v["settled"]),
            had: list(&v["had"]).into_iter().collect(),
            lamps: get(&v["lamps"]),
        })
    }
}

impl HaulSave {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn is_settled(&self, road: &str) -> bool {
        self.settled.iter().any(|r| r == road)
    }

    /// Whether the day's first journey is still to come.
    pub fn is_due(&self, day: u32) -> bool {
        self.day != Some(day)
    }

    /// The journey on `road` is over, `present` seconds of it with us. `None`: nothing to pay, or paid already.
    pub fn settle(&mut self, road: &str, o: &Outcome, present: f32, day: u32) -> Option<Pay> {
        if self.is_settled(road) {
            return None;
        }
        self.settled.push(road.to_owned());
        let old = self.settled.len().saturating_sub(SETTLED_KEPT);
        self.settled.drain(..old);
        let sound = |v: f32| if v.is_finite() { v.max(0.0) } else { 0.0 };
        if sound(present) < PRESENT.min(sound(o.secs) / 3.0).max(10.0) {
            return None;
        }
        let level = o.level.clamp(1, coop_sim::haul::MAX_LEVEL);
        let first = self.is_due(day);
        let way = sound(o.way).min(1.0);
        let part = if first { 1.0 } else { AGAIN };
        let part = part * if o.won { 1.0 } else { LOST * way };
        let lamps = 1.0 + LAMP * o.lamps.min(LAMPS) as f32;
        let of = |each: f32| (each * f32::from(level) * part * lamps).round() as u32;
        let mut pay = Pay {
            coins: of(COINS),
            xp: of(XP),
            level,
            ..Default::default()
        };
        if o.won {
            self.done += 1;
            self.lamps = self.lamps.saturating_add(o.lamps);
            pay.first_today = first;
            (pay.loot_rolls, pay.seals) = if first { (ROLLS, SEALS) } else { (1, 1) };
            if first {
                self.day = Some(day);
                pay.gift = Gift::ALL.into_iter().find(|g| !self.had.contains(g));
                self.had.extend(pay.gift);
            }
        }
        Some(pay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn end(won: bool, way: f32) -> Outcome {
        Outcome {
            won,
            way,
            lamps: 2,
            secs: 700.0,
            falls: 1,
            level: 30,
        }
    }

    #[test]
    fn a_journey_is_paid_once_and_in_full_once_a_day() {
        let mut s = HaulSave::default();
        let a = s.settle("haul-1-1e", &end(true, 1.0), 700.0, 5).unwrap();
        assert_eq!((a.gift, a.loot_rolls, a.seals), (Some(Gift::Lamp), 3, 6));
        assert_eq!(a.coins, 1320);
        assert!(s.settle("haul-1-1e", &end(true, 1.0), 700.0, 5).is_none());
        let b = s.settle("haul-2-1e", &end(true, 1.0), 700.0, 5).unwrap();
        assert!(b.gift.is_none() && b.coins * 5 < a.coins && b.loot_rolls == 1);
        let all: Vec<_> = (6..10)
            .map(|d| s.settle(&format!("haul-{d}-1e"), &end(true, 1.0), 700.0, d))
            .map(|p| p.unwrap().gift)
            .collect();
        assert_eq!(all, [Some(Gift::Dye), Some(Gift::Bell), None, None]);
        assert_eq!(s.done, 6);
    }

    #[test]
    fn a_lost_one_pays_by_the_way_and_leaves_the_day_open() {
        let mut s = HaulSave::default();
        let half = s.settle("a", &end(false, 0.5), 300.0, 5).unwrap();
        let far = s.settle("b", &end(false, 0.9), 300.0, 5).unwrap();
        assert!(half.coins < far.coins && half.gift.is_none() && half.loot_rolls == 0);
        assert!(s.is_due(5) && s.done == 0);
        let won = s.settle("c", &end(true, 1.0), 700.0, 5).unwrap();
        assert!(far.coins * 2 < won.coins && won.first_today);
        // Whoever only looked in gets nothing, and not later either.
        assert!(s.settle("d", &end(true, 1.0), 4.0, 6).is_none());
        assert!(s.settle("d", &end(true, 1.0), 700.0, 6).is_none());
        assert!(s.settle("e", &end(true, f32::NAN), f32::NAN, 6).is_none());
    }

    #[test]
    fn a_save_is_read_field_by_field() {
        let mut s = HaulSave::default();
        s.settle("a", &end(true, 1.0), 700.0, 5);
        let text = serde_json::to_string(&s).unwrap();
        assert_eq!(serde_json::from_str::<HaulSave>(&text).unwrap(), s);
        let odd = r#"{"done": 3, "day": "x", "had": ["lamp", "from_later"], "settled": [1, "b"]}"#;
        let s: HaulSave = serde_json::from_str(odd).unwrap();
        assert_eq!(
            (s.done, s.day, s.had.len(), s.settled.len()),
            (3, None, 1, 1)
        );
    }
}
