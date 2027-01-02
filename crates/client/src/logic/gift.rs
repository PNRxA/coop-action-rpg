//! Wick's training rack: one training weapon of the player's choice, free, once per character, from
//! the end of the first quest on (`QuestSave::training_weapon` keeps which). It can wait: every
//! talk with Wick offers it until it is taken, to old characters too.

use coop_protocol::{EquipSlot, Rarity, Slot};

use super::character::{Character, Look};
use super::items::{DefId, ITEM_DB, Item, ItemDef, item_def};
use super::quests::{QuestSave, state::FIRST_QUEST};
use super::skills::skills;
use super::stats::WeaponClass;

/// What is on the rack: every training weapon there is: what one swings, what shoots, what casts.
pub fn rack() -> Vec<&'static ItemDef> {
    let mut v: Vec<&ItemDef> = ITEM_DB.iter().filter(|d| d.is_starter()).collect();
    v.sort_by_key(|d| (d.weapon_class().map_or(0, |c| section(c).0), d.id));
    v
}

/// Where a kind of weapon hangs: its place in the order and the heading over it.
pub const fn section(class: WeaponClass) -> (u8, &'static str) {
    if class.is_magic() {
        (2, "Magic")
    } else if class.is_ranged() {
        (1, "Ranged")
    } else {
        (0, "Melee")
    }
}

/// How a kind of weapon plays, in one line.
pub const fn plays(class: WeaponClass) -> &'static str {
    match class {
        WeaponClass::ShortBlade => "Quick and even: three cuts, the third one harder.",
        WeaponClass::LongBlade => "Wide, heavier cuts in pairs, a little slower.",
        WeaponClass::Hammer => "One slow, crushing blow that sends foes flying.",
        WeaponClass::Spear => "The longest reach: hit before they can.",
        WeaponClass::Dagger => "Very fast, very short: get close, keep stabbing.",
        WeaponClass::Axe => "Heavy chops in threes. Slow, but each one counts.",
        WeaponClass::Staff => "Long and quick, soft hits that push foes away.",
        WeaponClass::Scythe => "Strong, sweeping cuts with a long reach. Slow.",
        WeaponClass::Bow => "Quick arrows from afar. Best while you jump and dash.",
        WeaponClass::Arbalest => "Hold to draw one heavy bolt. Best from far away.",
        WeaponClass::Sling => "Thrown stones that bounce, and hit harder for it.",
        WeaponClass::Wisplamp => "Hold, and steer a light through your foes. Let go in time.",
        WeaponClass::Spindle => "Needles tie foes together; then pull the thread tight.",
        WeaponClass::Censer => "Lob coals that burn where they land, then flare them up.",
    }
}

/// Name of the skill a weapon trains.
pub fn trains(class: WeaponClass) -> &'static str {
    &skills().weapon_skill(class).name
}

/// May this character still take one?
pub fn waiting(q: &QuestSave) -> bool {
    q.training_weapon.is_none() && q.is_done(FIRST_QUEST)
}

/// What became of the choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Taken {
    pub name: String,
    /// It is in the hand (else in the bag).
    pub in_hand: bool,
    /// What was in the hand before and is in the bag now.
    pub put_away: Option<String>,
}

impl Taken {
    pub fn text(&self) -> String {
        match (self.in_hand, &self.put_away) {
            (true, Some(old)) => format!("{} in hand. {old} is in your bag.", self.name),
            (true, None) => format!("{} in hand.", self.name),
            _ => format!("{} is in your bag.", self.name),
        }
    }
}

/// What the rack says to somebody who chose not to show their weapon: whatever they take, they would
/// see nothing of it.
pub fn unseen(c: &Character) -> Option<&'static str> {
    (c.look_on(Slot::Weapon) == Some(Look::Hidden)).then_some(
        "You hide your weapon, so none of these will show in your hand. To see it: menu > Wardrobe > Open the dressing room > Show weapon.",
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GiftError {
    NotWaiting,
    NotOnTheRack,
}

impl std::fmt::Display for GiftError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            GiftError::NotWaiting => "you have had yours",
            GiftError::NotOnTheRack => "not on the rack",
        })
    }
}

/// Still a beginner's weapon (or none): the new one goes straight into the hand.
fn beginners(worn: Option<&Item>) -> bool {
    worn.is_none_or(|w| w.rarity == Rarity::Common && w.upgrades == 0 && w.level_req() <= 1)
}

/// Takes `def` off the rack. Item and claim change together, or not at all.
pub fn take(c: &mut Character, def: DefId) -> Result<Taken, GiftError> {
    if !waiting(&c.quests) {
        return Err(GiftError::NotWaiting);
    }
    if !item_def(def).is_some_and(ItemDef::is_starter) {
        return Err(GiftError::NotOnTheRack);
    }
    let item = Item::new(def, 1);
    let name = item.display_name();
    let worn = c.equipment.get(&EquipSlot::Weapon).cloned();
    let in_hand = beginners(worn.as_ref());
    let to_bag = if in_hand { worn } else { Some(item.clone()) };
    let put_away = to_bag
        .as_ref()
        .filter(|_| in_hand)
        .map(|it| it.display_name());
    if let Some(it) = to_bag {
        c.add_item(it).map_err(|_| GiftError::NotOnTheRack)?;
    }
    if in_hand {
        c.unlock_look(&item);
        c.equipment.insert(EquipSlot::Weapon, item);
    }
    c.quests.training_weapon = Some(def);
    Ok(Taken {
        name,
        in_hand,
        put_away,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::quests::quests;

    /// Somebody who has just handed in the first quest.
    fn ready(name: &str) -> Character {
        let mut c = Character::new(name);
        c.quests.mark_done(quests(), FIRST_QUEST);
        c
    }

    #[test]
    fn every_kind_is_on_the_rack_with_a_line() {
        let rack = rack();
        for class in WeaponClass::ALL {
            let n = rack
                .iter()
                .filter(|d| d.weapon_class() == Some(class))
                .count();
            // (Everyone starts with a short blade.)
            assert_eq!(
                n,
                usize::from(class != WeaponClass::ShortBlade),
                "{class:?}"
            );
            let l = plays(class);
            assert!((20..=60).contains(&l.len()) && l.ends_with('.'), "{l}");
            assert!(!trains(class).is_empty());
        }
        let lines: std::collections::BTreeSet<_> = WeaponClass::ALL.map(plays).into();
        assert_eq!(lines.len(), WeaponClass::ALL.len(), "a line each");
        for d in rack {
            assert_eq!(d.level_req, 1, "{}: anyone can hold it", d.name);
        }
    }

    /// The lines say what the numbers do.
    #[test]
    fn the_lines_are_true() {
        let of = |c: WeaponClass| c.params();
        for c in WeaponClass::ALL.into_iter().filter(|c| !c.is_ranged()) {
            assert!(of(c).reach <= of(WeaponClass::Spear).reach);
            assert!(of(c).cooldown >= of(WeaponClass::Dagger).cooldown);
            assert!(of(c).cooldown <= of(WeaponClass::Hammer).cooldown);
            assert!(of(c).knockback <= of(WeaponClass::Hammer).knockback);
        }
    }

    /// Chosen in the creator and forgotten: the bow off the rack was in the hand, and nothing to see.
    #[test]
    fn a_hidden_weapon_is_said_so() {
        let mut c = ready("Ash");
        assert_eq!(unseen(&c), None);
        c.set_look(Slot::Weapon, Some(Look::Hidden));
        let said = unseen(&c).unwrap();
        assert!(said.contains("hide") && said.contains("Show weapon"));
        take(&mut c, 134).unwrap();
        assert!(unseen(&c).is_some(), "another kind is hidden just the same");
        c.set_look(Slot::Weapon, None);
        assert_eq!(unseen(&c), None);
    }

    #[test]
    fn one_each_and_only_after_the_first_quest() {
        let mut c = Character::new("Ash");
        assert_eq!(take(&mut c, 134), Err(GiftError::NotWaiting));
        c.quests.mark_done(quests(), FIRST_QUEST);
        assert_eq!(take(&mut c, 131), Err(GiftError::NotOnTheRack));
        let got = take(&mut c, 134).unwrap();
        assert!(got.in_hand);
        assert_eq!(c.wielded(), Some(WeaponClass::Bow));
        assert_eq!(c.bag.count_of(101), 1, "the old blade stays");
        assert_eq!(take(&mut c, 135), Err(GiftError::NotWaiting));
        // After a restart as well.
        let mut again = Character::from_json(&c.to_json()).unwrap();
        assert!(!waiting(&again.quests));
        assert_eq!(take(&mut again, 134), Err(GiftError::NotWaiting));
        assert_eq!(again.equipment, c.equipment);
        // A friend's is their own.
        let mut friend = ready("Bo");
        assert!(take(&mut friend, 112).is_ok());
    }

    #[test]
    fn a_better_weapon_stays_in_the_hand() {
        let mut c = ready("Old");
        let mut good = Item::new(101, 1);
        good.upgrades = 2;
        c.equipment.insert(EquipSlot::Weapon, good.clone());
        let got = take(&mut c, 134).unwrap();
        assert!(!got.in_hand);
        assert_eq!(c.equipment[&EquipSlot::Weapon], good);
        assert_eq!(c.bag.count_of(134), 1);
    }

    #[test]
    fn skipping_the_tutorial_keeps_the_claim() {
        let mut c = Character::new("Quick");
        let mut q = std::mem::take(&mut c.quests);
        struct W;
        impl crate::logic::quests::QuestWorld for W {
            fn skill_level(&self, _: &str) -> u16 {
                1
            }
            fn item_count(&self, _: u16) -> u32 {
                0
            }
            fn take_items(&mut self, _: u16, _: u32) -> bool {
                false
            }
            fn boss_defeated(&self, _: &str) -> bool {
                false
            }
            fn coins(&self) -> u32 {
                0
            }
            fn zone(&self) -> &str {
                "hub"
            }
            fn tile_pos(&self) -> (f32, f32) {
                (0.0, 0.0)
            }
            fn allies_here(&self) -> usize {
                0
            }
            fn now(&self) -> u64 {
                0
            }
            fn discovered(
                &self,
                _: crate::logic::quests::data::DiscoverWhat,
                _: Option<&str>,
            ) -> u32 {
                0
            }
        }
        q.bootstrap(quests(), false, &mut W);
        assert!(!waiting(&q));
        q.skip_onboarding(quests(), &mut W);
        assert!(waiting(&q));
        // Somebody from before there were quests, too.
        let mut old = QuestSave::default();
        old.bootstrap(quests(), true, &mut W);
        assert!(waiting(&old));
    }
}
