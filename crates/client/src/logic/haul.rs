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

/// Notes in Hob's hand, tied to the cart's handle: to be read by whoever has only pushed for a while.
pub const NOTES: [&str; 12] = [
    "'If you can read this, the lamp's still lit. Good.'",
    "'Lift with the legs. I didn't.'",
    "'She squeaks on the left. That's her singing.'",
    "'Don't count the lamps. I counted the lamps.'",
    "'Somebody lit these every night. Imagine the oil.'",
    "'Nearly turned back here. Tuesday.'",
    "'Nearly turned back here as well.'",
    "'There's a biscuit under the seat.' It's crossed out.",
    "'If it's quiet, it's only listening.'",
    "'Talk to her. Not about hills.'",
    "'Sorry about the wheel.'",
    "'Mile's End waves if you wave. It did, anyway.'",
];
/// The first one anybody ever reads.
pub const FIRST_NOTE: &str = "A note on the handle, in Hob's hand: 'Left knee first.'";
/// So many on one journey; the first after so much pushing in peace, and so long between two (s).
const NOTES_EACH: usize = 6;
const NOTE_AFTER: f32 = 7.0;
const NOTE_EVERY: f32 = 22.0;

/// Which of them comes next on a journey.
#[derive(Debug, Clone, Default)]
pub struct Notes {
    read: usize,
    calm: f32,
    wait: f32,
}

impl Notes {
    /// `calm`: our shoulder is to her, she rolls, and nobody is about. `new`: we have never been at Mile's End.
    pub fn tick(&mut self, dt: f32, calm: bool, seed: u32, new: bool) -> Option<&'static str> {
        self.wait -= dt;
        self.calm = if calm { self.calm + dt } else { 0.0 };
        if self.calm < NOTE_AFTER || self.wait > 0.0 || self.read >= NOTES_EACH {
            return None;
        }
        let n = self.read;
        (self.read, self.wait) = (n + 1, NOTE_EVERY);
        // (Two of them belong one behind the other: every journey begins somewhere else, and goes through them in order.)
        let at = (seed as usize % NOTES.len() + n) % NOTES.len();
        Some(if new && n == 0 { FIRST_NOTE } else { NOTES[at] })
    }
}

/// How far behind her whoever pushes as number `place` walks (px): in rows of four, or the last of many would be out of her reach.
pub fn behind(place: usize) -> f32 {
    let (row, at) = (place / 4, place % 4);
    50.0 + 11.0 * at as f32 - 2.5 * (row % 4) as f32
}

/// How much of the journey went by with us between two states of it, by the zone's clock: ours runs slow on a slow machine. (s)
pub fn passed(was: f32, is: f32) -> f32 {
    (sound(is) - sound(was)).clamp(0.0, 10.0)
}

/// Where the cart is for whoever can't see her, in words. (The road leads to the right.)
pub fn whereabouts(feet: super::math::V2, cart: super::math::V2) -> &'static str {
    let d = cart - feet;
    match () {
        () if d.y.abs() > d.x.abs() && d.y < 0.0 => "She is above you",
        () if d.y.abs() > d.x.abs() => "She is below you",
        () if d.x < 0.0 => "She is behind you",
        () => "She is ahead of you",
    }
}

/// A hazard ward keeps out so much of the dark at most (percent): the light has to mean something at every level.
const WARDED: i32 = 50;

/// What the dark takes in a second of somebody with so much Max HP and hazard ward.
pub fn dark_bite(max_hp: i32, ward_pct: i32) -> i32 {
    let kept = (100 - ward_pct.clamp(0, WARDED)) as f32 / 100.0;
    ((max_hp as f32 * coop_sim::haul::DARK_TAKES * kept).round() as i32).max(1)
}

/// How often something is asked for that doesn't come about: then we have gone on, and don't want it any more.
const ASKS: u8 = 3;

/// Something we asked the zone for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ask {
    pub act: coop_sim::haul::run::Act,
    pub arg: u32,
    every: f32,
    t: f32,
    times: u8,
}

/// What becomes of it now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asks {
    Waits,
    Again,
    GivesUp,
}

impl Ask {
    pub fn new(act: coop_sim::haul::run::Act, arg: u32, every: f32) -> Self {
        Self {
            act,
            arg,
            every,
            t: every,
            times: 1,
        }
    }

    pub fn tick(&mut self, dt: f32) -> Asks {
        self.t -= dt;
        if self.t > 0.0 {
            return Asks::Waits;
        }
        if self.times >= ASKS {
            return Asks::GivesUp;
        }
        (self.t, self.times) = (self.every, self.times + 1);
        Asks::Again
    }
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
    /// The day of the last lost one that was paid by the day's first journey.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lost_day: Option<u32>,
    /// Roads that are settled, the newest last.
    pub settled: Vec<String>,
    pub had: BTreeSet<Gift>,
    /// Waylamps that burned at the end of a journey, all in all.
    pub lamps: u32,
    /// The journey we are on, or were on last, as long as it isn't settled.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub on: Option<Under>,
}

/// A journey that isn't over for us: whoever goes and comes back has been there as long as they were.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Under {
    pub road: String,
    /// How long we have been with it (s).
    pub present: f32,
    /// When we were there last (server time, s).
    pub at: u64,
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
            lost_day: get(&v["lost_day"]),
            settled: list(&v["settled"]),
            had: list(&v["had"]).into_iter().collect(),
            lamps: get(&v["lamps"]),
            on: get(&v["on"]),
        })
    }
}

fn sound(v: f32) -> f32 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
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

    /// We come to `road`: how long we have been with its journey already (s).
    pub fn comes(&self, road: &str) -> f32 {
        let on = self.on.as_ref().filter(|o| o.road == road);
        on.map_or(0.0, |o| sound(o.present))
    }

    /// It is under way, `present` seconds of it with us by now.
    pub fn stays(&mut self, road: &str, present: f32, now: u64) {
        if !self.is_settled(road) {
            self.on = Some(Under {
                road: road.to_owned(),
                present,
                at: now,
            });
        }
    }

    /// A journey we left that may still wait for us.
    pub fn waits(&self, now: u64) -> Option<&str> {
        let held = coop_sim::haul::HELD as u64;
        let on = self.on.as_ref();
        let on = on.filter(|o| now.abs_diff(o.at) < held && !self.is_settled(&o.road));
        on.map(|o| o.road.as_str())
    }

    /// The journey on `road` is over, `present` seconds of it with us. `None`: nothing to pay, or paid already.
    pub fn settle(&mut self, road: &str, o: &Outcome, present: f32, day: u32) -> Option<Pay> {
        if self.is_settled(road) {
            return None;
        }
        self.settled.push(road.to_owned());
        self.on.take_if(|o| o.road == road);
        let old = self.settled.len().saturating_sub(SETTLED_KEPT);
        self.settled.drain(..old);
        if sound(present) < PRESENT.min(sound(o.secs) / 3.0).max(10.0) {
            return None;
        }
        let level = o.level.clamp(1, coop_sim::haul::MAX_LEVEL);
        let first = self.is_due(day);
        let way = sound(o.way).min(1.0);
        let part = if first { 1.0 } else { AGAIN };
        // (Lost: half of it once a day, then no more than another one that is won.)
        let again = first && !o.won && self.lost_day == Some(day);
        let part = match o.won {
            true => part,
            false if again => AGAIN * way,
            false => part * LOST * way,
        };
        if first && !o.won {
            self.lost_day = Some(day);
        }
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
        let far = s.settle("b", &end(false, 0.9), 300.0, 4).unwrap();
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
    fn hobs_notes_come_in_peace_one_at_a_time_and_never_twice() {
        for seed in 0..40 {
            let mut notes = Notes::default();
            let mut got: Vec<(u32, &str)> = Vec::new();
            for t in 0..6000u32 {
                // (A foe comes by now and then.)
                let calm = t % 400 > 60;
                let text = notes.tick(0.1, calm, seed, seed == 3);
                assert!(text.is_none() || calm);
                got.extend(text.map(|x| (t, x)));
            }
            assert_eq!(got.len(), NOTES_EACH);
            assert!(got.windows(2).all(|w| w[1].0 - w[0].0 >= 219));
            assert_eq!(got[0].1 == FIRST_NOTE, seed == 3);
            let all: BTreeSet<&str> = got.iter().map(|g| g.1).collect();
            assert_eq!(all.len(), got.len());
        }
        let mut notes = Notes::default();
        assert!((0..9000).all(|_| notes.tick(0.1, false, 1, true).is_none()));
    }

    #[test]
    fn whoever_drops_out_and_comes_back_was_there_all_the_same() {
        let mut s = HaulSave::default();
        s.stays("haul-1-1e", 600.0, 1000);
        // (Their game ends here, and starts again.)
        let mut s: HaulSave = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(s.waits(1060), Some("haul-1-1e"));
        assert_eq!((s.waits(1095), s.waits(1)), (None, None));
        assert_eq!((s.comes("haul-1-1e"), s.comes("haul-2-1e")), (600.0, 0.0));
        let present = s.comes("haul-1-1e") + 5.0;
        let pay = s.settle("haul-1-1e", &end(true, 1.0), present, 5);
        assert!(pay.is_some_and(|p| p.first_today));
        // It is over: nothing to go back to, and nothing that is counted for another one.
        s.stays("haul-1-1e", 700.0, 1100);
        assert!(s.on.is_none() && s.waits(1100).is_none());
        // Going from one road to another doesn't add up.
        s.stays("haul-2-1e", 300.0, 2000);
        assert_eq!(s.comes("haul-3-1e"), 0.0);
        let odd = r#"{"done": 1, "on": {"road": 4}}"#;
        assert!(serde_json::from_str::<HaulSave>(odd).unwrap().on.is_none());
    }

    #[test]
    fn time_with_her_goes_by_the_zones_clock() {
        // (A state a second, and some in between; one that hangs for long doesn't count it all.)
        let states = [30.0, 31.0, 31.4, 32.4, 32.4, 600.0];
        let all: f32 = states.windows(2).map(|w| passed(w[0], w[1])).sum();
        assert!((all - 12.4).abs() < 1e-3, "{all}");
        assert_eq!((passed(50.0, 3.0), passed(f32::NAN, 2.0)), (0.0, 2.0));
        assert_eq!(passed(1.0, f32::INFINITY), 0.0);
    }

    #[test]
    fn everybody_who_pushes_is_within_her_reach() {
        use coop_sim::haul::run::PUSH_REACH;
        let all: Vec<f32> = (0..16).map(behind).collect();
        assert!(
            all.iter().all(|d| (40.0..PUSH_REACH + 20.0).contains(d)),
            "{all:?}"
        );
        let set: BTreeSet<i32> = all.iter().map(|d| (d * 10.0) as i32).collect();
        assert_eq!(set.len(), all.len(), "two in one place");
    }

    #[test]
    fn what_does_not_come_about_is_not_asked_for_for_ever() {
        let mut a = Ask::new(coop_sim::haul::run::Act::Take, 3, 1.2);
        let got: Vec<Asks> = (0..100).map(|_| a.tick(0.1)).collect();
        assert_eq!(got.iter().filter(|g| **g == Asks::Again).count(), 2);
        assert_eq!(got.last(), Some(&Asks::GivesUp));
    }

    #[test]
    fn half_a_days_pay_for_a_lost_one_comes_once_a_day() {
        let mut s = HaulSave::default();
        let coins = |s: &mut HaulSave, road: &str, won, day| {
            s.settle(road, &end(won, 0.9), 700.0, day).unwrap().coins
        };
        // (1320 for a whole one.)
        assert_eq!(coins(&mut s, "a", false, 5), 594);
        assert_eq!(coins(&mut s, "b", false, 5), 198);
        assert_eq!(coins(&mut s, "c", false, 5), 198);
        // The first one that is won pays in full all the same.
        let won = s.settle("d", &end(true, 1.0), 700.0, 5).unwrap();
        assert!(won.first_today && won.coins == 1320);
        assert_eq!(
            coins(&mut s, "e", false, 5),
            99,
            "as before, after a first one"
        );
        // Another day, and not forgotten by a restart.
        assert_eq!(coins(&mut s, "f", false, 6), 594);
        let mut s: HaulSave = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(coins(&mut s, "g", false, 6), 198);
    }

    #[test]
    fn whoever_cannot_see_her_hears_where_she_is() {
        use crate::logic::math::V2;
        let at = |x, y| whereabouts(V2::new(1000.0, 500.0), V2::new(x, y));
        assert_eq!(at(300.0, 470.0), "She is behind you");
        assert_eq!(at(1900.0, 560.0), "She is ahead of you");
        assert_eq!(at(1060.0, 200.0), "She is above you");
        assert_eq!(at(960.0, 800.0), "She is below you");
    }

    #[test]
    fn a_ward_keeps_out_half_of_the_dark_at_most() {
        // (Max HP of a typical character of level 32.)
        let all = [0, 20, 50, 70, 80, 400].map(|ward| dark_bite(178, ward));
        assert_eq!(all, [7, 6, 4, 4, 4, 4]);
        assert_eq!((dark_bite(178, -50), dark_bite(3, 80)), (7, 1));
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
