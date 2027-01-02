//! Trophies: earned automatically by what the character has actually done, read from the save
//! (so a character from before lodgings gets everything it already earned), shown as plaques on
//! the trophy board of its lodging. Ids are sent in the layout: never renumber.
//!
//! | ids | for |
//! | --- | --- |
//! | 1-6 | first victory over the Lantern Colossus, the Kilnwraith, the Soughmother, the Falselight, the Counterpoise, the Caretaker |
//! | 10-12 | a Gold rank in each Lantern Trial |
//! | 20-23 | the Sounding: fathoms 5, 10, 15, 20 |
//! | 30-36 | compendium: every creature kind of the first three acts, 30 zones found, 100 items, 25 recipes discovered, every creature kind of the wind and the water (acts 4 and 5), every creature kind of the Plumbless (act 6), every creature kind of the Eaves (act 7) |
//! | 40-42 | Total level 250, 500, 800 |
//! | 50-53 | professions: 25 and 250 crafts, 100 and 1000 materials gathered |
//! | 60-64 | co-op: a world event, ten world events, a trial cleared together, Kinship 25, a trial with four or more |
//! | 100 + skill wire id | mastery: a skill at level 50 |

use crate::logic::character::Character;
use crate::logic::compendium::Compendium;

/// Plaque icon (`assets/lodgings/trophies.png` column).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Plaque {
    Boss,
    Trial,
    Sounding,
    Compendium,
    Skill,
    Profession,
    Coop,
    Total,
}

impl Plaque {
    pub fn column(self) -> usize {
        self as usize
    }
}

/// One trophy as shown on its plaque.
#[derive(Debug, Clone, PartialEq)]
pub struct Trophy {
    pub id: u16,
    pub name: String,
    /// What the plaque says.
    pub text: String,
    pub plaque: Plaque,
}

const BOSSES: [(&str, &str); 6] = [
    ("colossus", "the Lantern Colossus"),
    ("kilnwraith", "the Kilnwraith"),
    ("soughmother", "the Soughmother"),
    ("falselight", "the Falselight"),
    ("counterpoise", "the Counterpoise"),
    ("caretaker", "the Caretaker"),
];
const DEPTHS: [u16; 4] = [5, 10, 15, 20];
const TOTALS: [u32; 3] = [250, 500, 800];
const MASTERY: u16 = 50;

/// Everything a trophy id means (None: unknown id, e.g. from a newer game).
pub fn info(id: u16) -> Option<Trophy> {
    let t = |name: String, text: String, plaque| {
        Some(Trophy {
            id,
            name,
            text,
            plaque,
        })
    };
    match id {
        1..=6 => {
            let (_, name) = BOSSES[usize::from(id - 1)];
            let short = name.trim_start_matches("the ");
            t(
                format!("{short} Felled"),
                format!("Stood against {name} and won."),
                Plaque::Boss,
            )
        }
        10..=13 => {
            let k = crate::logic::trials::TrialKind::ALL[usize::from(id - 10)];
            t(
                format!("Gold: {}", k.name()),
                format!("A Gold rank in the {}.", k.name()),
                Plaque::Trial,
            )
        }
        20..=23 => {
            let d = DEPTHS[usize::from(id - 20)];
            t(
                format!("Fathom {d}"),
                format!("Sounded the well to fathom {d} and came back up."),
                Plaque::Sounding,
            )
        }
        30 => t(
            "Bestiary".into(),
            "Met every kind of creature from the moss down to the foundry, sword first.".into(),
            Plaque::Compendium,
        ),
        31 => t(
            "Far Wanderer".into(),
            "Found thirty places worth a name.".into(),
            Plaque::Compendium,
        ),
        32 => t(
            "Collector".into(),
            "A hundred different things, catalogued.".into(),
            Plaque::Compendium,
        ),
        33 => t(
            "Recipe Keeper".into(),
            "Twenty-five recipes found by note or by experiment.".into(),
            Plaque::Compendium,
        ),
        34 => t(
            "Deep Bestiary".into(),
            "Met everything that lives in the wind and the water below, and was not invited."
                .into(),
            Plaque::Compendium,
        ),
        35 => t(
            "Loose Bestiary".into(),
            "Met everything that lives where nothing falls, and put it down.".into(),
            Plaque::Compendium,
        ),
        36 => t(
            "Dusted Bestiary".into(),
            "Met everything that was put away upstairs, and aired it.".into(),
            Plaque::Compendium,
        ),
        40..=42 => {
            let n = TOTALS[usize::from(id - 40)];
            t(
                format!("Total Level {n}"),
                format!("Every skill together reached {n}."),
                Plaque::Total,
            )
        }
        50 => t(
            "Handy".into(),
            "Twenty-five things made at a station.".into(),
            Plaque::Profession,
        ),
        51 => t(
            "Master of the Bench".into(),
            "Two hundred and fifty things made at a station.".into(),
            Plaque::Profession,
        ),
        52 => t(
            "Gatherer".into(),
            "A hundred materials gathered from the world.".into(),
            Plaque::Profession,
        ),
        53 => t(
            "Provider".into(),
            "A thousand materials gathered from the world.".into(),
            Plaque::Profession,
        ),
        60 => t(
            "Answered the Horn".into(),
            "Helped finish a world event.".into(),
            Plaque::Coop,
        ),
        61 => t(
            "Ten Horns".into(),
            "Helped finish ten world events.".into(),
            Plaque::Coop,
        ),
        62 => t(
            "Trial Companions".into(),
            "Cleared a Lantern Trial with friends.".into(),
            Plaque::Coop,
        ),
        63 => t(
            "Kindred Spirit".into(),
            "Kinship 25: a friend to everyone in Lanternrest.".into(),
            Plaque::Coop,
        ),
        64 => t(
            "Lantern Procession".into(),
            "Cleared a Lantern Trial with four or more.".into(),
            Plaque::Coop,
        ),
        100..=199 => {
            let s = crate::logic::skills::skills()
                .skills
                .iter()
                .find(|s| u16::from(s.num) == id - 100)?;
            t(
                format!("Master of {}", s.name),
                format!("{} at level {MASTERY}.", s.name),
                Plaque::Skill,
            )
        }
        _ => None,
    }
}

/// Every trophy the character has earned, in id order. `zones_total` is unused today (the
/// zone trophy counts places found); `comp` is the account's compendium.
pub fn earned(c: &Character, comp: &Compendium) -> Vec<u16> {
    let mut out = Vec::new();
    for (i, (key, _)) in BOSSES.iter().enumerate() {
        if c.bosses_defeated.contains(*key) {
            out.push(1 + i as u16);
        }
    }
    for k in crate::logic::trials::TrialKind::ALL {
        if c.trials
            .best(k)
            .is_some_and(|b| b.rank == Some(crate::logic::trials::Rank::Gold))
        {
            out.push(10 + u16::from(k.num()));
        }
    }
    for (i, d) in DEPTHS.iter().enumerate() {
        if c.sounding.best >= *d {
            out.push(20 + i as u16);
        }
    }
    use crate::logic::compendium::{DEEP_KINDS, DUSK_KINDS, ENEMY_KINDS, FIRST_KINDS};
    let (first, deep, dusk, eaves) = (
        &ENEMY_KINDS[..FIRST_KINDS],
        &ENEMY_KINDS[FIRST_KINDS..DEEP_KINDS],
        &ENEMY_KINDS[DEEP_KINDS..DUSK_KINDS],
        &ENEMY_KINDS[DUSK_KINDS..],
    );
    let met = |kinds: &[(&str, &str)]| {
        kinds
            .iter()
            .all(|(k, _)| comp.kills.get(*k).copied().unwrap_or(0) > 0)
    };
    if met(first) {
        out.push(30);
    }
    if comp.zones.len() >= 30 {
        out.push(31);
    }
    if comp.items.len() >= 100 {
        out.push(32);
    }
    if comp.recipes.len() >= 25 {
        out.push(33);
    }
    if met(deep) {
        out.push(34);
    }
    if met(dusk) {
        out.push(35);
    }
    if met(eaves) {
        out.push(36);
    }
    let total = c.total_level();
    for (i, n) in TOTALS.iter().enumerate() {
        if total >= *n {
            out.push(40 + i as u16);
        }
    }
    let crafted: u32 = c.prof.crafted.values().sum();
    let gathered: u32 = c.prof.gathered.values().sum();
    if crafted >= 25 {
        out.push(50);
    }
    if crafted >= 250 {
        out.push(51);
    }
    if gathered >= 100 {
        out.push(52);
    }
    if gathered >= 1000 {
        out.push(53);
    }
    let events = c.coop.events_paid().len();
    if events >= 1 {
        out.push(60);
    }
    if events >= 10 {
        out.push(61);
    }
    let best_party = crate::logic::trials::TrialKind::ALL
        .iter()
        .filter_map(|k| c.trials.best(*k))
        .filter(|b| b.clears > 0)
        .map(|b| b.party)
        .max()
        .unwrap_or(0);
    if best_party >= 2 {
        out.push(62);
    }
    if c.skill_level(crate::logic::skills::xp::ids::KINSHIP) >= 25 {
        out.push(63);
    }
    if best_party >= 4 {
        out.push(64);
    }
    for s in &crate::logic::skills::skills().skills {
        if c.skill_level(&s.id) >= MASTERY {
            out.push(100 + u16::from(s.num));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_character_has_no_trophies() {
        let c = Character::new("New");
        assert!(earned(&c, &Compendium::default()).is_empty());
    }

    #[test]
    fn trophies_come_from_the_save() {
        let mut c = Character::new("Vet");
        c.bosses_defeated.insert("colossus".into());
        c.bosses_defeated.insert("soughmother".into());
        c.bosses_defeated.insert("falselight".into());
        c.sounding.best = 12;
        c.prof.crafted.insert("hearthcraft".into(), 30);
        let mut comp = Compendium::default();
        let kinds = crate::logic::compendium::ENEMY_KINDS;
        for (k, _) in &kinds[..crate::logic::compendium::FIRST_KINDS] {
            comp.kills.insert((*k).to_owned(), 1);
        }
        let got = earned(&c, &comp);
        assert_eq!(got, vec![1, 3, 4, 20, 21, 30, 50]);
        let deep = crate::logic::compendium::DEEP_KINDS;
        for (k, _) in &kinds[..deep] {
            comp.kills.insert((*k).to_owned(), 1);
        }
        let now = earned(&c, &comp);
        assert!(now.contains(&34) && !now.contains(&35), "acts 4 and 5");
        let dusk = crate::logic::compendium::DUSK_KINDS;
        for (k, _) in &kinds[deep..dusk] {
            comp.kills.insert((*k).to_owned(), 1);
        }
        let now = earned(&c, &comp);
        assert!(
            now.contains(&35) && !now.contains(&36),
            "the Plumbless' creatures, whatever came after"
        );
        for (k, _) in &kinds[dusk..] {
            comp.kills.insert((*k).to_owned(), 1);
        }
        assert!(earned(&c, &comp).contains(&36), "the Eaves' creatures");
        c.bosses_defeated.insert("counterpoise".into());
        assert!(earned(&c, &comp).contains(&5));
        c.bosses_defeated.insert("caretaker".into());
        assert!(earned(&c, &comp).contains(&6));
        for id in got {
            let t = info(id).unwrap();
            assert!(!t.name.is_empty() && t.text.ends_with('.'), "{t:?}");
        }
    }

    #[test]
    fn every_skill_has_a_mastery_trophy() {
        let cat = crate::logic::skills::skills();
        assert_eq!(cat.skills.len(), 30);
        // Every trophy there is fits on the board (7 x 10 plaques) and in a layout.
        let all = (0..=u16::MAX).filter(|id| info(*id).is_some()).count();
        assert!(all <= 70.min(coop_protocol::LODGING_MAX_TROPHIES), "{all}");
        for s in &cat.skills {
            let t = info(100 + u16::from(s.num)).unwrap();
            assert!(t.name.contains(&s.name));
        }
        assert!(info(9999).is_none());
        assert!(info(7).is_none());
    }

    /// A character saved before lodgings existed (no `lodging` field) gets the trophies its
    /// save already shows, and a starter room.
    #[test]
    fn an_old_save_gets_what_it_earned() {
        let mut old = Character::new("Old Timer");
        old.bosses_defeated.insert("kilnwraith".into());
        old.sounding.best = 5;
        let mut v: serde_json::Value = serde_json::from_str(&old.to_json()).unwrap();
        v["character"].as_object_mut().unwrap().remove("lodging");
        let text = v.to_string();
        assert!(!text.contains("\"lodging\""));
        let c = Character::from_json(&text).unwrap();
        assert_eq!(earned(&c, &Compendium::default()), vec![2, 20]);
        assert_eq!(c.lodging.room, super::super::layout::Room::default());
    }
}
