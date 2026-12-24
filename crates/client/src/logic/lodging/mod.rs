//! Lodgings: a personal, decoratable room for every character, reached from a door in
//! Lanternrest, that friends can visit (docs/LODGINGS.md). Engine-free rules:
//!
//! - [`catalog`]: the furnishings (data from the art tool), sources and prices;
//! - [`layout`]: the room grid, placement rules, collisions, surfaces and the budget;
//! - [`trophies`]: trophies derived from the save;
//! - [`guest`]: the guest book and admiring;
//! - [`wire`]: the layout on the network, bounded and validated on receipt;
//! - this module: the save ([`LodgingSave`]: what the character owns and how the room is
//!   arranged), buying and earning furnishings, what a rack may display, and room zone ids.
//!
//! - [`visit`]: whose doors the hub door lists, the players who are away among them;
//! - [`keep`]: when the owner's client gives the room to a server that keeps the world.
//!
//! A room is an instanced zone, `lodge-<owner>` ([`Owner`]), built on demand from
//! `levels/lodgings/lodge.zone` on every client (like the Sounding's rooms and trial runs);
//! never saved as the last zone, not on the map.

pub mod catalog;
pub mod guest;
pub mod keep;
pub mod layout;
pub mod trophies;
pub mod visit;
pub mod wire;

use std::collections::{BTreeMap, BTreeSet};

use coop_protocol::{PlayerId, PublicId};
use serde::{Deserialize, Serialize};

use self::catalog::{Catalog, Func, Source};
use self::layout::Room;
use crate::logic::account::Account;
use crate::logic::character::Character;

/// Zone id prefix of a lodging.
pub const PREFIX: &str = "lodge-";
/// The hand-made room every lodging is built from.
pub const BASE_ZONE: &str = "lodge";
pub const LEVELS_DIR: &str = "res://levels/lodgings";
/// Most of one piece a character can own.
pub const MAX_OWNED: u16 = 9;

/// Whose room it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Owner {
    /// A player the world knows across visits: `lodge-p<16 hex>`. The same room every time,
    /// with or without them.
    Known(PublicId),
    /// Somebody without an identity, by connection: `lodge-<hex>` (solo: `lodge-0`).
    Conn(u32),
}

impl Owner {
    /// The player on connection `id` who is `who` to the world.
    pub fn new(id: PlayerId, who: PublicId) -> Self {
        if who.is_none() {
            Owner::Conn(id.0)
        } else {
            Owner::Known(who)
        }
    }

    pub fn zone_id(self) -> String {
        match self {
            Owner::Known(who) => format!("{PREFIX}p{who}"),
            Owner::Conn(id) => format!("{PREFIX}{id:x}"),
        }
    }
}

/// The owner of a lodging zone id.
pub fn owner_of(zone: &str) -> Option<Owner> {
    let id = zone.strip_prefix(PREFIX)?;
    let owner = match id.strip_prefix('p') {
        Some(hex) => Owner::Known(PublicId(u64::from_str_radix(hex, 16).ok()?)),
        None => Owner::Conn(u32::from_str_radix(id, 16).ok()?),
    };
    // One spelling each (no sign, no leading zeros, no capitals).
    (owner != Owner::Known(PublicId::NONE) && owner.zone_id() == zone).then_some(owner)
}

pub fn is_lodge(zone: &str) -> bool {
    owner_of(zone).is_some()
}

/// Door settings (`LodgingLayout::door`).
pub const DOOR_OPEN: u8 = 0;
pub const DOOR_PARTY: u8 = 1;
pub const DOOR_CLOSED: u8 = 2;
pub const DOORS: [&str; 3] = ["Open to everyone", "Party only", "Closed"];

/// Refusal reasons (`LodgingMsg::Refused`).
pub const REFUSED_CLOSED: u8 = 0;
pub const REFUSED_PARTY: u8 = 1;
pub const REFUSED_AWAY: u8 = 2;
/// (From the server only.)
pub const REFUSED_NO_ROOM: u8 = 255;

pub fn refusal_text(reason: u8) -> &'static str {
    match reason {
        REFUSED_CLOSED => "The door is closed",
        REFUSED_PARTY => {
            "The door is open to party members only (players who have shared a zone with them this session)"
        }
        _ => "Nobody answers the door",
    }
}

/// Why the server doesn't open the door of a player who is away (`StoredLodging::reason`).
pub fn stored_refusal_text(reason: u8) -> &'static str {
    match reason {
        REFUSED_PARTY => {
            "The door is open to party members only (players who have shared a zone with them)"
        }
        REFUSED_NO_ROOM => "There is no room behind this door yet",
        _ => "The door is closed",
    }
}

/// Does the owner's door let `visitor` in? `met`: they shared a zone with the owner this
/// session ("party only" means your actual adventuring companions in a world anyone can join).
pub fn door_admits(door: u8, met: bool) -> Result<(), u8> {
    match door {
        DOOR_OPEN => Ok(()),
        DOOR_PARTY if met => Ok(()),
        DOOR_PARTY => Err(REFUSED_PARTY),
        _ => Err(REFUSED_CLOSED),
    }
}

/// Everything about a character's lodging (a defaulted field within save v5: older saves load
/// with the starter room and nothing bought).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct LodgingSave {
    /// Pieces bought, crafted or earned (starter pieces are owned implicitly, once each).
    pub owned: BTreeMap<String, u16>,
    /// Rule-based sources already granted (quest, boss, event, depth), by furnishing key.
    pub claimed: BTreeSet<String>,
    pub room: Room,
    pub door: u8,
    pub book: Vec<guest::Note>,
    pub admire: guest::AdmireLog,
    /// Counts layout changes (the wire `rev`).
    pub rev: u32,
    /// The owner visited their room (onboarding, quest).
    pub visited: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuyError {
    Unknown,
    NotForSale,
    CantAfford,
    /// Already owns the most of it.
    Full,
}

impl std::fmt::Display for BuyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            BuyError::Unknown => "unknown piece",
            BuyError::NotForSale => "not for sale",
            BuyError::CantAfford => "you can't afford it",
            BuyError::Full => "you have as many as you could want",
        })
    }
}

impl LodgingSave {
    /// How many of `key` the character owns.
    pub fn owned_count(&self, cat: &Catalog, key: &str) -> usize {
        let Some(d) = cat.get(key) else { return 0 };
        let base = usize::from(matches!(d.source, Source::Starter));
        base + usize::from(self.owned.get(key).copied().unwrap_or(0))
    }

    /// One more of `key` (crafted, earned). False if it's unknown or the most already.
    pub fn grant(&mut self, cat: &Catalog, key: &str) -> bool {
        if cat.get(key).is_none() || self.owned_count(cat, key) >= usize::from(MAX_OWNED) {
            return false;
        }
        *self.owned.entry(key.to_owned()).or_default() += 1;
        true
    }

    /// Pieces in storage (owned, not placed): (key, how many).
    pub fn stored(&self, cat: &Catalog) -> Vec<(String, usize)> {
        cat.all()
            .iter()
            .filter_map(|d| {
                let n = self
                    .owned_count(cat, &d.key)
                    .saturating_sub(self.room.count_of(&d.key));
                (n > 0).then(|| (d.key.clone(), n))
            })
            .collect()
    }

    /// Buys `key` at Bram's cart with `coins`: a pure sink (furnishings can't be sold, traded
    /// or salvaged).
    pub fn buy(&mut self, cat: &Catalog, key: &str, coins: &mut u32) -> Result<u32, BuyError> {
        let d = cat.get(key).ok_or(BuyError::Unknown)?;
        if d.source != Source::Vendor {
            return Err(BuyError::NotForSale);
        }
        self.pay_and_grant(cat, key, d.price, coins)
    }

    /// Buys `key` at the trial shop with seals.
    pub fn buy_with_seals(
        &mut self,
        cat: &Catalog,
        key: &str,
        seals: &mut u32,
    ) -> Result<u32, BuyError> {
        let d = cat.get(key).ok_or(BuyError::Unknown)?;
        if d.source != Source::Seals {
            return Err(BuyError::NotForSale);
        }
        self.pay_and_grant(cat, key, d.price, seals)
    }

    fn pay_and_grant(
        &mut self,
        cat: &Catalog,
        key: &str,
        price: u32,
        purse: &mut u32,
    ) -> Result<u32, BuyError> {
        if self.owned_count(cat, key) >= usize::from(MAX_OWNED) {
            return Err(BuyError::Full);
        }
        if *purse < price {
            return Err(BuyError::CantAfford);
        }
        *purse -= price;
        self.grant(cat, key);
        Ok(price)
    }

    /// A change to the room (the wire revision moves on).
    pub fn touch(&mut self) {
        self.rev = self.rev.wrapping_add(1);
    }
}

/// Rule-based furnishings the character has earned but not been given yet (quests, first boss
/// victories, the first world event of each kind, Sounding depths, the account's deeds). Reads the
/// save, so a character from before lodgings gets what it already earned. Grants each once.
pub fn claim_earned(
    a: &Account,
    c: &mut Character,
    event_kinds_done: &BTreeSet<String>,
) -> Vec<String> {
    let cat = catalog::catalog();
    let mut got = Vec::new();
    for d in cat.all() {
        if c.lodging.claimed.contains(&d.key) {
            continue;
        }
        let earned = match &d.source {
            Source::Quest { quest } => c.quests.is_done(quest),
            Source::Boss { boss } => c.bosses_defeated.contains(boss),
            Source::Event { event } => event_kinds_done.contains(event),
            Source::Sounding { depth } => c.sounding.best >= *depth,
            Source::Instrument { instrument } => c.music.instruments.contains(instrument),
            Source::Deed { deed } => crate::logic::deeds::step_done(a, deed),
            _ => false,
        };
        if earned {
            c.lodging.claimed.insert(d.key.clone());
            c.lodging.grant(cat, &d.key);
            got.push(d.key.clone());
        }
    }
    got
}

/// World event kinds this character has been paid for (from the paid-events log and the
/// schedule, a pure function of the slot). Only events of the real schedule count (a test
/// schedule, `--world-event=`, has another period and its own kinds).
pub fn event_kinds_done(c: &Character) -> BTreeSet<String> {
    let cfg = crate::logic::world_events::ScheduleCfg::default();
    c.coop
        .events_paid()
        .iter()
        .filter(|k| k.period == cfg.period)
        .map(|k| {
            let s = crate::logic::world_events::event_of_slot(k.slot, &cfg);
            event_key(s.kind).to_owned()
        })
        .collect()
}

pub fn event_key(k: crate::logic::world_events::EventKind) -> &'static str {
    use crate::logic::world_events::EventKind;
    match k {
        EventKind::Vigil => "vigil",
        EventKind::Hunt => "hunt",
        EventKind::Rush => "glowfall",
    }
}

/// Does the character own an item with this definition id (bag, worn, the account stash)? A
/// rack only *shows* what you own: nothing is moved, consumed or copied.
pub fn owns_item(c: &Character, acct: &Account, def: u16) -> bool {
    c.bag.iter().any(|(_, it)| it.def == def)
        || c.equipment.values().any(|it| it.def == def)
        || c.kit.relics.iter().any(|it| it.def == def)
        || acct.stash.iter().any(|(_, it)| it.def == def)
}

/// Item ids the owner may put on a display of kind `f` (weapons on racks, relics on shelves),
/// distinct, in a stable order.
pub fn displayable(c: &Character, acct: &Account, f: Func) -> Vec<u16> {
    use crate::logic::items::ItemKind;
    let mut ids: BTreeSet<u16> = BTreeSet::new();
    let all = c
        .bag
        .iter()
        .map(|(_, it)| it.def)
        .chain(c.equipment.values().map(|it| it.def))
        .chain(c.kit.relics.iter().map(|it| it.def))
        .chain(acct.stash.iter().map(|(_, it)| it.def));
    for def in all {
        let Some(d) = crate::logic::items::item_def(def) else {
            continue;
        };
        let ok = match f {
            Func::WeaponRack => {
                matches!(d.kind, ItemKind::Equip { .. })
                    && d.equip_slot() == Some(coop_protocol::EquipSlot::Weapon)
            }
            Func::RelicShelf => matches!(d.kind, ItemKind::Relic(_)),
            _ => false,
        };
        if ok {
            ids.insert(def);
        }
    }
    ids.into_iter().collect()
}

/// Drops displayed items the owner no longer owns (sold, traded away): the display empties,
/// the item never comes back.
pub fn prune_displays(c: &mut Character, acct: &Account) {
    let keep: Vec<Vec<u16>> = c
        .lodging
        .room
        .items
        .iter()
        .map(|p| {
            p.shown
                .iter()
                .copied()
                .filter(|&d| owns_item(c, acct, d))
                .collect()
        })
        .collect();
    for (p, k) in c.lodging.room.items.iter_mut().zip(keep) {
        p.shown = k;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::items::Item;

    #[test]
    fn zone_ids_round_trip_and_reject_lookalikes() {
        let conns = [0u32, 1, 9, 0x2a, 0xffff_ffff].map(Owner::Conn);
        let known = [1u64, 0xab, u64::MAX].map(|w| Owner::Known(PublicId(w)));
        for o in conns.into_iter().chain(known) {
            let zone = o.zone_id();
            assert_eq!(owner_of(&zone), Some(o));
            assert!(zone.len() <= coop_protocol::MAX_ZONE_LEN);
            assert_eq!(coop_protocol::normalize_zone(&zone), zone);
        }
        assert_eq!(Owner::Conn(0).zone_id(), "lodge-0");
        assert_eq!(
            Owner::Known(PublicId(0xab)).zone_id(),
            "lodge-p00000000000000ab"
        );
        for bad in [
            "lodge-",
            "lodge-x",
            "lodge-01",
            "lodge-123456789",
            "lodge-+1",
            "lodgex-1",
            "hub",
            "lodge--1",
            "lodge-A",
            "lodge-p",
            "lodge-pab",
            "lodge-p0000000000000000",
            "lodge-p+0000000000000ab",
            "lodge-p00000000000000AB",
            "lodge-p000000000000000ab",
        ] {
            assert_eq!(owner_of(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_known_player_has_the_same_room_on_every_connection() {
        let who = PublicId(7);
        assert_eq!(Owner::new(PlayerId(3), who), Owner::new(PlayerId(9), who));
        assert_ne!(
            Owner::new(PlayerId(3), PublicId::NONE),
            Owner::new(PlayerId(9), PublicId::NONE)
        );
    }

    /// The hand-made room matches the grid the rules use, and everything in it can be reached.
    #[test]
    fn the_base_room_fits_the_grid_and_is_walkable() {
        use crate::logic::zone::{Cell, LodgeObj, ObjKind, ZoneDef};
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../godot/levels/lodgings/lodge.zone");
        let z = ZoneDef::parse(&std::fs::read_to_string(&p).unwrap()).unwrap();
        assert_eq!(z.id, BASE_ZONE);
        // Inside: columns 2.. (x = 32 px), floor at row 19 (y = 304 px), ceiling row 2.
        let inside_w = (2..z.width)
            .take_while(|&x| z.cell(x, 18) != Cell::Solid)
            .count();
        assert_eq!(
            inside_w * 2,
            usize::from(layout::GRID_W),
            "inside width in cells"
        );
        assert_eq!(z.cell(2, 19), Cell::Solid);
        assert_eq!(z.cell(2, 18), Cell::Air);
        assert_eq!(z.cell(2, 2), Cell::Solid);
        assert_eq!(z.cell(2, 3), Cell::Air);
        assert_eq!((19 - 3) * 2, usize::from(layout::GRID_H));
        for want in [LodgeObj::Exit, LodgeObj::Ledger] {
            let o = z
                .objects
                .iter()
                .find(|o| o.kind == ObjKind::Lodge(want))
                .unwrap();
            // In the door's corner (kept clear of furnishings).
            assert!(o.cell.0 * 2 - 4 >= i32::from(layout::DOOR_X0), "{want:?}");
        }
        assert!(crate::logic::reach::unreachable(&z).is_empty());
        assert!(owner_of(BASE_ZONE).is_none());
    }

    #[test]
    fn doors_admit_by_setting() {
        assert_eq!(door_admits(DOOR_OPEN, false), Ok(()));
        assert_eq!(door_admits(DOOR_PARTY, true), Ok(()));
        assert_eq!(door_admits(DOOR_PARTY, false), Err(REFUSED_PARTY));
        assert_eq!(door_admits(DOOR_CLOSED, true), Err(REFUSED_CLOSED));
        assert_eq!(door_admits(77, true), Err(REFUSED_CLOSED));
    }

    #[test]
    fn buying_is_a_sink_and_capped() {
        let cat = catalog::catalog();
        let mut s = LodgingSave::default();
        let mut coins = 10_000;
        let price = cat.get("pine_bench").unwrap().price;
        assert_eq!(s.buy(cat, "pine_bench", &mut coins), Ok(price));
        assert_eq!(coins, 10_000 - price);
        assert_eq!(
            s.buy(cat, "colossus_core", &mut coins),
            Err(BuyError::NotForSale)
        );
        assert_eq!(
            s.buy(cat, "seal_banner", &mut coins),
            Err(BuyError::NotForSale)
        );
        let mut poor = 5;
        assert_eq!(
            s.buy(cat, "pine_bench", &mut poor),
            Err(BuyError::CantAfford)
        );
        assert_eq!(poor, 5);
        while s.buy(cat, "pine_bench", &mut coins).is_ok() {}
        assert_eq!(s.owned_count(cat, "pine_bench"), usize::from(MAX_OWNED));
        let mut seals = 100;
        let sp = cat.get("seal_banner").unwrap().price;
        assert_eq!(s.buy_with_seals(cat, "seal_banner", &mut seals), Ok(sp));
        assert_eq!(seals, 100 - sp);
    }

    #[test]
    fn an_instrument_brings_its_stand() {
        let mut c = Character::new("Fiddler");
        let none = BTreeSet::new();
        assert!(claim_earned(&Account::default(), &mut c, &none).is_empty());
        c.music.give(crate::logic::music::Instrument::Fiddle);
        assert_eq!(
            claim_earned(&Account::default(), &mut c, &none),
            ["stand_fiddle"]
        );
        assert!(claim_earned(&Account::default(), &mut c, &none).is_empty());
    }

    #[test]
    fn earned_furnishings_are_granted_once_even_retroactively() {
        let mut c = Character::new("Vet");
        c.bosses_defeated.insert("colossus".into());
        c.sounding.best = 11;
        let mut kinds = BTreeSet::new();
        kinds.insert("hunt".to_owned());
        let got = claim_earned(&Account::default(), &mut c, &kinds);
        assert_eq!(
            got,
            vec![
                "colossus_core",
                "hunt_trophy",
                "well_bucket",
                "deep_lantern"
            ]
        );
        assert!(claim_earned(&Account::default(), &mut c, &kinds).is_empty());
        let cat = catalog::catalog();
        assert_eq!(c.lodging.owned_count(cat, "colossus_core"), 1);
        // Placing and storing it again changes nothing about what is owned.
        let i = c
            .lodging
            .room
            .place(cat, "colossus_core", 50, 0, 0, 1)
            .unwrap();
        c.lodging.room.remove(cat, i).unwrap();
        assert!(claim_earned(&Account::default(), &mut c, &kinds).is_empty());
        assert_eq!(c.lodging.owned_count(cat, "colossus_core"), 1);
    }

    #[test]
    fn event_kinds_come_from_real_schedule_slots_only() {
        use crate::logic::world_events::{EventKey, ScheduleCfg, event_of_slot};
        let cfg = ScheduleCfg::default();
        let mut c = Character::new("Eventful");
        c.coop.events.paid.push(EventKey {
            period: cfg.period,
            slot: 1234,
        });
        // A test schedule's event (another period) says nothing about real kinds.
        c.coop.events.paid.push(EventKey {
            period: 60,
            slot: 99,
        });
        let want = event_key(event_of_slot(1234, &cfg).kind).to_owned();
        assert_eq!(
            event_kinds_done(&c).into_iter().collect::<Vec<_>>(),
            vec![want]
        );
    }

    #[test]
    fn displays_show_only_what_you_own_and_move_nothing() {
        let mut c = Character::new("Shower");
        let acct = Account::default();
        let weapons = displayable(&c, &acct, Func::WeaponRack);
        // The starter weapon is worn.
        assert!(!weapons.is_empty());
        let w = weapons[0];
        let bag_before = c.bag.clone();
        let eq_before = c.equipment.clone();
        c.lodging.room.items.push(layout::Placed {
            key: "weapon_rack".into(),
            x: 30,
            y: 10,
            shown: vec![w, 4242],
            ..Default::default()
        });
        prune_displays(&mut c, &acct);
        assert_eq!(c.lodging.room.items.last().unwrap().shown, vec![w]);
        assert_eq!(c.bag, bag_before);
        assert_eq!(c.equipment, eq_before);
        // Sold / traded away: the rack empties.
        c.equipment.clear();
        prune_displays(&mut c, &acct);
        assert!(c.lodging.room.items.last().unwrap().shown.is_empty());
        // Relics on shelves only.
        c.bag.add(Item::new(701, 1)).ok();
        assert!(displayable(&c, &acct, Func::RelicShelf).contains(&701));
        assert!(!displayable(&c, &acct, Func::WeaponRack).contains(&701));
    }
}
