//! How well a companion knows you. Each companion of the account has one [`Bond`]: experience from
//! being out while you play, and how it looks when it is out (its name, colour, accessory). Bond is
//! its own track, not one of the skills: see docs/COMPANIONS.md ("Bonding") for why.

use coop_protocol::{Appearance, Style, normalize_companion_name};
use serde::{Deserialize, Serialize};

use super::super::account::Account;
use super::super::cosmetic_catalog::{
    CosExtra, Extra, catalog, extra_unlocked, key_extra, key_wear,
};
use super::perk::Perk;

pub const MAX_LEVEL: u8 = 10;
/// Total bond needed for each level (index 0 = level 1, just met).
pub const LEVELS: [u32; MAX_LEVEL as usize] = [0, 20, 60, 120, 200, 300, 430, 590, 780, 1000];
/// Level from which its perk works.
pub const PERK_LEVEL: u8 = 2;
/// Level from which it greets you after a journey.
pub const GREET_LEVEL: u8 = 5;
/// Level from which it dances when you do.
pub const DANCE_LEVEL: u8 = 9;
/// Level from which its perk reaches a little farther.
pub const KEEN_LEVEL: u8 = 10;
/// Levels that bring its second, third and fourth colour.
pub const COLOUR_LEVELS: [u8; 3] = [4, 7, 10];
/// Levels that bring its first, second and third accessory.
pub const WEAR_LEVELS: [u8; 3] = [3, 6, 8];

/// Something you did with a companion out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    Kill,
    Boss,
    Harvest,
    Rest,
    Zone,
    Quest,
    Pet,
}

impl Deed {
    pub const fn bond(self) -> u32 {
        match self {
            Deed::Kill => 2,
            Deed::Harvest => 3,
            Deed::Pet => 3,
            Deed::Rest => 6,
            Deed::Zone => 10,
            Deed::Quest => 12,
            Deed::Boss => 25,
        }
    }
}

/// Kills or harvests between two rests that count (resting over and over is no company).
pub const REST_AFTER: u32 = 3;
/// Seconds between two pettings that count.
pub const PET_EVERY: f32 = 180.0;

/// One companion of the account.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Bond {
    pub xp: u32,
    /// Its name (empty = it goes by its species).
    pub name: String,
    /// Index into its colours.
    pub colour: u8,
    /// Accessory number it wears (0 = none).
    pub wears: u8,
}

pub fn level_of(xp: u32) -> u8 {
    LEVELS.iter().filter(|need| xp >= **need).count() as u8
}

impl Bond {
    pub fn level(&self) -> u8 {
        level_of(self.xp)
    }

    /// Bond into this level and what the next needs (`None` at the top).
    pub fn progress(&self) -> Option<(u32, u32)> {
        let l = usize::from(self.level());
        let next = *LEVELS.get(l)?;
        let from = LEVELS[l - 1];
        Some((self.xp - from, next - from))
    }

    /// Adds bond; returns the levels reached (empty if none).
    pub fn add(&mut self, xp: u32) -> std::ops::RangeInclusive<u8> {
        let before = self.level();
        self.xp = self
            .xp
            .saturating_add(xp)
            .min(LEVELS[usize::from(MAX_LEVEL) - 1]);
        before + 1..=self.level()
    }

    /// `found`: the accessories the account has found.
    fn sanitize(&mut self, e: &CosExtra, found: &[u8]) {
        self.xp = self.xp.min(LEVELS[usize::from(MAX_LEVEL) - 1]);
        self.name = normalize_companion_name(&self.name);
        if !colour_open(self.level(), self.colour) || usize::from(self.colour) >= e.colours.len() {
            self.colour = 0;
        }
        let may =
            found.contains(&self.wears) || wears_open(self.level(), e).any(|n| n == self.wears);
        if self.wears != 0 && !may {
            self.wears = 0;
        }
    }
}

/// Level that brings colour `i`.
pub fn colour_level(i: u8) -> u8 {
    match i {
        0 => 1,
        i => COLOUR_LEVELS
            .get(usize::from(i) - 1)
            .copied()
            .unwrap_or(u8::MAX),
    }
}

pub fn colour_open(level: u8, i: u8) -> bool {
    level >= colour_level(i)
}

/// Accessory numbers `e` may wear at `level`.
pub fn wears_open(level: u8, e: &CosExtra) -> impl Iterator<Item = u8> + '_ {
    e.wears
        .iter()
        .zip(WEAR_LEVELS)
        .filter(move |(_, l)| level >= *l)
        .filter_map(|(id, _)| catalog().accessory_by_id(id).map(|a| a.num))
}

/// Accessories the account has found, by number: any companion may wear them, however close.
pub fn wears_found(acct: &Account) -> Vec<u8> {
    catalog()
        .accessories
        .iter()
        .filter(|a| a.found && acct.cosmetics.contains(&key_wear(&a.id)))
        .map(|a| a.num)
        .collect()
}

/// What reaching `level` brings to `e`, in words (toasts, the Companions tab).
pub fn level_brings(e: &CosExtra, level: u8) -> Vec<String> {
    let mut out = Vec::new();
    if level == PERK_LEVEL
        && let Some(p) = e.perk
    {
        out.push(format!("perk: {}", p.name()));
    }
    if let Some(i) = COLOUR_LEVELS.iter().position(|l| *l == level)
        && let Some(c) = e.colours.get(i + 1)
    {
        out.push(format!("colour: {}", c.name));
    }
    if let Some(i) = WEAR_LEVELS.iter().position(|l| *l == level)
        && let Some(a) = e.wears.get(i).and_then(|id| catalog().accessory_by_id(id))
    {
        out.push(format!("accessory: {}", a.name));
    }
    if level == GREET_LEVEL {
        out.push("greets you after a journey".into());
    }
    if level == DANCE_LEVEL {
        out.push("dances when you do".into());
    }
    if level == KEEN_LEVEL {
        out.push("keener perk".into());
    }
    out
}

fn by_num(num: u8) -> Option<&'static CosExtra> {
    catalog()
        .extra(Extra::Companion, num)
        .filter(|e| e.num != 0)
}

/// The companion `num`, if the account has met it.
pub fn owned(acct: &Account, num: u8) -> Option<&'static CosExtra> {
    by_num(num).filter(|e| extra_unlocked(acct, Extra::Companion, e))
}

/// How many companions the account has met.
pub fn met(acct: &Account) -> usize {
    catalog()
        .companions
        .iter()
        .filter(|e| extra_unlocked(acct, Extra::Companion, e))
        .count()
}

/// The account's record of `num` (a fresh one if there is none yet).
pub fn record(acct: &Account, num: u8) -> Bond {
    by_num(num)
        .and_then(|e| acct.companions.get(&e.id).cloned())
        .unwrap_or_default()
}

/// Puts companion `num` into a look the way the account keeps it (0 = nobody).
pub fn dress(acct: &Account, style: &mut Style, num: u8) {
    let b = record(acct, num);
    style.companion = num;
    style.companion_bond = if num == 0 { 0 } else { b.level() };
    style.companion_name = b.name;
    style.companion_colour = b.colour;
    style.companion_wears = b.wears;
}

/// Writes the name in `style` into the account's record of that companion (the dressing room's
/// name field).
pub fn keep_name(acct: &mut Account, style: &Style) {
    if let Some(e) = by_num(style.companion) {
        let b = acct.companions.entry(e.id.clone()).or_default();
        b.name = normalize_companion_name(&style.companion_name);
    }
}

/// Brings a loaded character and the account together: a companion out since before bonds existed
/// gets its record (keeping the name it was given); otherwise the account's record wins, for
/// another character may have changed it.
pub fn reconcile(acct: &mut Account, look: &mut Appearance) {
    let num = look.style.companion;
    let Some(e) = by_num(num) else {
        dress(acct, &mut look.style, 0);
        return;
    };
    // (`dress` writes a bond of at least 1: 0 is a look from before bonds, whose name was the
    // character's own. The first name any of them brings is kept.)
    let old = look.style.companion_bond == 0 && !look.style.companion_name.trim().is_empty();
    let named = acct
        .companions
        .get(&e.id)
        .is_some_and(|b| !b.name.is_empty());
    if !acct.companions.contains_key(&e.id) || (old && !named) {
        keep_name(acct, &look.style);
    }
    dress(acct, &mut look.style, num);
}

/// Grants a companion. True if it was new.
pub fn grant(acct: &mut Account, id: &str) -> bool {
    catalog()
        .companions
        .iter()
        .any(|e| e.id == id && acct.cosmetics.insert(key_extra(Extra::Companion, id)))
}

/// The perk of the companion that is out, once it knows its owner well enough; and whether it is
/// at its keenest.
pub fn active_perk(style: &Style) -> Option<(Perk, bool)> {
    let e = by_num(style.companion)?;
    (style.companion_bond >= PERK_LEVEL)
        .then_some(e.perk)
        .flatten()
        .map(|p| (p, style.companion_bond >= KEEN_LEVEL))
}

/// Account sanitising: only companions there are, with a look they may have.
pub fn sanitize(acct: &mut Account) {
    let found = wears_found(acct);
    acct.companions.retain(|id, b| {
        let e = catalog().companions.iter().find(|e| e.id == *id);
        if let Some(e) = e {
            b.sanitize(e, &found);
        }
        e.is_some()
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::cosmetic_catalog::key_extra;

    fn moth() -> &'static CosExtra {
        catalog()
            .companions
            .iter()
            .find(|e| e.id == "glow_moth")
            .unwrap()
    }

    #[test]
    fn levels_rise_with_bond_and_stop_at_the_top() {
        assert!(LEVELS.windows(2).all(|w| w[0] < w[1]));
        let mut b = Bond::default();
        assert_eq!((b.level(), b.progress()), (1, Some((0, 20))));
        assert!(b.add(19).is_empty());
        assert_eq!(b.add(1), 2..=2);
        assert_eq!(b.progress(), Some((0, 40)));
        assert_eq!(b.add(200), 3..=5, "several levels at once are all named");
        b.add(u32::MAX);
        assert_eq!((b.level(), b.progress()), (MAX_LEVEL, None));
        assert!(b.add(50).is_empty());
        assert_eq!(b.xp, LEVELS[9]);
    }

    #[test]
    fn every_level_brings_something_to_everyone() {
        for e in &catalog().companions {
            for l in 2..=MAX_LEVEL {
                assert!(!level_brings(e, l).is_empty(), "{} level {l}", e.id);
            }
            assert!(level_brings(e, 1).is_empty());
            assert_eq!(wears_open(MAX_LEVEL, e).count(), 3, "{}", e.id);
            assert_eq!(wears_open(1, e).count(), 0);
        }
        assert!(colour_open(1, 0) && !colour_open(3, 1) && colour_open(4, 1));
        assert!(!colour_open(MAX_LEVEL, 4), "there is no fifth colour");
    }

    /// The first perk comes within a zone or two; the last level is weeks of evenings, not a grind
    /// one fight could do.
    #[test]
    fn the_pace_is_gentle() {
        let kills = |xp: u32| xp / Deed::Kill.bond();
        assert!(kills(LEVELS[1]) <= 12);
        assert!(kills(LEVELS[9]) >= 400);
        assert!(Deed::Boss.bond() < LEVELS[2]);
    }

    #[test]
    fn records_travel_with_the_account() {
        let e = moth();
        let mut acct = Account::default();
        assert!(owned(&acct, e.num).is_none());
        assert!(grant(&mut acct, "glow_moth"));
        assert!(!grant(&mut acct, "glow_moth"), "once");
        assert!(!grant(&mut acct, "no_such_beast"));
        assert_eq!(met(&acct), 1);
        // A look from before bonds: its name is kept, and becomes the account's.
        let mut look = Appearance::default();
        look.style.companion = e.num;
        look.style.companion_name = "Pip".into();
        reconcile(&mut acct, &mut look);
        assert_eq!(look.style.companion_name, "Pip");
        assert_eq!(look.style.companion_bond, 1);
        assert_eq!(acct.companions["glow_moth"].name, "Pip");
        // Another character renamed and dressed it meanwhile.
        let b = acct.companions.get_mut("glow_moth").unwrap();
        b.add(LEVELS[9]);
        (b.name, b.colour, b.wears) = ("Moss".into(), 2, 1);
        reconcile(&mut acct, &mut look);
        let st = &look.style;
        assert_eq!(st.companion_name, "Moss");
        assert_eq!(
            (st.companion_colour, st.companion_wears, st.companion_bond),
            (2, 1, 10)
        );
        assert_eq!(active_perk(st), Some((Perk::Lamp, true)));
        // Saved and loaded.
        let back = Account::from_json(&acct.to_json()).unwrap();
        assert_eq!(back.companions, acct.companions);
        // Nobody out: nothing left of the last one.
        dress(&acct, &mut look.style, 0);
        assert_eq!(look.style, Style::default());
    }

    /// Before bonds each character named its own: whoever is played first, no name is lost to an
    /// unnamed one, and one taken off on purpose later stays off.
    #[test]
    fn an_old_name_survives_another_character_played_first() {
        let mut acct = Account::default();
        grant(&mut acct, "glow_moth");
        let look = |name: &str| {
            let mut l = Appearance::default();
            l.style.companion = moth().num;
            l.style.companion_name = name.into();
            l
        };
        let (mut a, mut b) = (look(""), look("Pip"));
        reconcile(&mut acct, &mut a);
        reconcile(&mut acct, &mut b);
        assert_eq!(b.style.companion_name, "Pip");
        reconcile(&mut acct, &mut a);
        assert_eq!(a.style.companion_name, "Pip");
        acct.companions.get_mut("glow_moth").unwrap().name.clear();
        reconcile(&mut acct, &mut b);
        assert_eq!(b.style.companion_name, "", "the account's word counts now");
    }

    #[test]
    fn damaged_records_are_mended() {
        let mut acct = Account::default();
        acct.cosmetics
            .insert(key_extra(Extra::Companion, "glow_moth"));
        acct.companions.insert(
            "glow_moth".into(),
            Bond {
                xp: u32::MAX,
                name: "A very long name indeed\n".into(),
                colour: 9,
                wears: 200,
            },
        );
        acct.companions.insert("dragon".into(), Bond::default());
        sanitize(&mut acct);
        assert_eq!(acct.companions.len(), 1);
        let b = &acct.companions["glow_moth"];
        assert_eq!((b.level(), b.colour, b.wears), (10, 0, 0));
        assert_eq!(b.name.chars().count(), 14);
        // Colours and accessories it isn't close enough for.
        let b = acct.companions.get_mut("glow_moth").unwrap();
        (b.xp, b.colour, b.wears) = (0, 1, 1);
        sanitize(&mut acct);
        let b = &acct.companions["glow_moth"];
        assert_eq!((b.colour, b.wears), (0, 0));
    }

    #[test]
    fn a_new_friend_has_no_perk_yet() {
        let mut st = Style {
            companion: moth().num,
            companion_bond: 1,
            ..Style::default()
        };
        assert_eq!(active_perk(&st), None);
        st.companion_bond = PERK_LEVEL;
        assert_eq!(active_perk(&st), Some((Perk::Lamp, false)));
        st.companion = 250;
        assert_eq!(active_perk(&st), None, "unknown species");
    }

    #[test]
    fn a_found_accessory_suits_every_companion_of_the_account() {
        let pin = catalog().accessory_by_id("shard_pin").unwrap();
        let mut acct = Account::default();
        grant(&mut acct, "glow_moth");
        let worn = Bond {
            wears: pin.num,
            ..Bond::default()
        };
        acct.companions.insert("glow_moth".into(), worn.clone());
        sanitize(&mut acct);
        assert_eq!(acct.companions["glow_moth"].wears, 0, "not found yet");
        assert!(acct.cosmetics.insert(key_wear("shard_pin")));
        acct.companions.insert("glow_moth".into(), worn);
        let back = Account::from_json(&acct.to_json()).unwrap();
        assert_eq!(back.companions["glow_moth"].wears, pin.num);
        assert_eq!(wears_found(&back), [pin.num]);
    }
}
