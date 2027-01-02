//! Named gear (docs/NAMED_GEAR.md): pieces with a name, a look, one source and one effect that
//! changes how one fights; sets of them open more. Ids 1701-1729 (landing 2: 1730-1732; Old Fathom: 1733, 1734).
//!
//! This module says what there is and what is worn ([`Worn`]); [`fight`] holds the rules of the
//! effects, [`source`] where the pieces come from and how bad luck ends. What a session does with it
//! is in `nodes/game/named.rs`.

use std::sync::OnceLock;

use coop_protocol::{EquipSlot, Rarity, Slot};

use super::items::{DefId, Item, ItemDef, ItemKind, roll_affixes};
use super::kit::data::EffectKind;
use super::kit::relic::Bonuses;
use super::loot::Rng;
use super::stats::Stat::{
    self, Attack as ATK, Crit as CRIT, DashCooldown as DASH, Defence as DEF, MaxHp as HP,
    MoveSpeed as SPD,
};
use super::stats::WeaponClass::{self, *};

pub mod fight;
pub mod source;
#[cfg(test)]
mod tests;

/// Tiles, for the words (rules count pixels).
const TILE: f32 = 16.0;

/// What a piece does. The order is the pieces' (`Power as usize` = id - 1701): append only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Power {
    Shade,
    Pause,
    CellarDoor,
    ArmsLength,
    SmallPrint,
    RoundTrip,
    KindRegards,
    LastStraw,
    Homesick,
    RunningRepairs,
    KnockOn,
    ComeAlong,
    HandMeDown,
    GuestFire,
    Keyhole,
    Doorkeeper,
    HeavyWelcome,
    Matron,
    Blanket,
    Apron,
    Prompter,
    EchoCoat,
    CueCloak,
    Stilts,
    PaperWings,
    Juggler,
    Duster,
    Goodbyes,
    StandIn,
    CandleThief,
    LongShadow,
    Yesterday,
    DeepPockets,
    OwedAndPaid,
}

impl Power {
    pub fn describe(self) -> String {
        use fight::*;
        match self {
            Power::Shade => format!(
                "Your dash leaves a shade behind for {SHADE_SECS} seconds. When you slash, it slashes too, from \
                 where it stands ({SHADE_PCT}%)."
            ),
            Power::Pause => format!(
                "Wait a second between blows and the next does {PAUSE_PCT}% damage. Blows in a hurry do \
                 {HASTY_PCT}%."
            ),
            Power::CellarDoor => format!(
                "A down-slash that ends a fall of {} tiles or more bursts all round. The deeper the fall, \
                 the harder.",
                DOOR_FALL / TILE
            ),
            Power::ArmsLength => format!(
                "The far end of your reach does {TIP_PCT}% damage, anything nearer {CLOSE_PCT}%."
            ),
            Power::SmallPrint => format!(
                "Every blow adds a slip to a foe, up to {MAX_SLIPS}. A charged blow collects them: \
                 +{SLIP_PCT}% each."
            ),
            Power::RoundTrip => format!(
                "The last blow of a combo throws the axe's ghost. It cuts on the way out and on the way \
                 home ({AXE_PCT}%)."
            ),
            Power::KindRegards => format!(
                "Every {REGARDS_EVERY}th blow that lands rings the bell: friends within {} tiles get back \
                 {REGARDS_FRIENDS}% of their health, you {REGARDS_SELF}%.",
                PARTY / TILE
            ),
            Power::LastStraw => format!(
                "Blows do {STRAW_PCT}% damage. A foe below {STRAW_BELOW}% of its health falls to the next one; \
                 the big ones take {STRAW_BIG_PCT}% then."
            ),
            Power::Homesick => format!(
                "Arrows that hit nobody turn round and fly home, through whoever is in the way \
                 ({HOMESICK_PCT}%), and back into the quiver."
            ),
            Power::RunningRepairs => format!(
                "A dash loads a bolt at once. Left alone, it loads at {REPAIRS_PCT}% of the usual pace."
            ),
            Power::KnockOn => format!(
                "Wherever a stone skips, it knocks: everyone round that spot takes {KNOCK_PCT}%."
            ),
            Power::ComeAlong => format!(
                "Foes within {} tiles of your wisp go after it, not after you. The big ones know better.",
                COME_RADIUS / TILE
            ),
            Power::HandMeDown => format!(
                "When a knotted foe falls, its knots go to the next one within {} tiles.",
                HAND_DOWN / TILE
            ),
            Power::GuestFire => format!(
                "Your burning ground is a hearth to you and your friends: who stands in it takes \
                 {HEARTH_WARD}% less and gets back {HEARTH_HEAL}% every {HEARTH_EVERY} seconds."
            ),
            Power::Keyhole => {
                "Stand still for a moment and whatever flies at you from in front rings off, if a blade could strike it down.".to_owned()
            }
            Power::Doorkeeper => format!(
                "Once you are hit, you stand your ground: {STOUT_WARD}% less from every blow for \
                 {STOUT_SECS} seconds, and nothing moves you."
            ),
            Power::HeavyWelcome => format!(
                "Landing from {} tiles or more shakes everyone near you off their feet.",
                WELCOME_FALL / TILE
            ),
            Power::Matron => format!(
                "A tonic you drink also does friends within {} tiles half as much good. Yours do you \
                 {MATRON_OWN}% more.",
                PARTY / TILE
            ),
            Power::Blanket => {
                "Blows don't break your Hearthmend, and do half as much while you kneel.".to_owned()
            }
            Power::Apron => format!(
                "Each foe that falls near you sends a light to whoever of you is worst hurt: {APRON_PCT}% \
                 of their health."
            ),
            Power::Prompter => format!(
                "Using an ability quickens you and friends within {} tiles for {PROMPT_SECS} seconds.",
                PARTY / TILE
            ),
            Power::EchoCoat => format!(
                "After an ability, your next blow lands twice ({ECHO_PCT}% the second time)."
            ),
            Power::CueCloak => format!(
                "Blows on a foe that burns, freezes, is poisoned or limned bring {CUE_KINDLE} more kindle."
            ),
            Power::Stilts => {
                "A down-slash that lands bounces you a third higher.".to_owned()
            }
            Power::PaperWings => format!(
                "Hold Jump while you fall to glide, for {GLIDE_SECS} seconds a flight."
            ),
            Power::Juggler => {
                "An up-slash keeps a foe hanging in the air for a moment. The big ones stay where they are."
                    .to_owned()
            }
            Power::Duster => {
                format!("Dashing through a foe cuts it ({DUSTER_PCT}%).")
            }
            Power::Goodbyes => {
                "Dash through a foe and you may dash again at once.".to_owned()
            }
            Power::CandleThief => format!(
                "When an elite falls near you, you take what made it one: its shell, haste or cover for \
                 {THEFT_SECS} seconds, or its fire goes off among the others."
            ),
            Power::LongShadow => format!(
                "A blow of yours that fells a foe goes on: the next one within {} tiles takes {REACH_PCT}% \
                 of it.",
                REACH / TILE
            ),
            Power::Yesterday => format!(
                "A blow that would cost you {REWIND_SHARE}% of your health or more doesn't: you are where you \
                 stood {REWIND_BACK} seconds ago. It needs {REWIND_EVERY} seconds for the next."
            ),
            Power::DeepPockets => format!(
                "Shots you strike out of the air go into your pockets, up to {POCKETS}. Your next charged blow \
                 gives them all back ({POCKET_PCT}% each)."
            ),
            Power::OwedAndPaid => format!(
                "A third of every blow you take is only owed: it comes off over {OWED_SECS} seconds. Every blow \
                 you land in that time pays off a part of it."
            ),
            Power::StandIn => format!(
                "When you are hit, a stand-in takes your place for {STANDIN_SECS} seconds and foes go for \
                 it. It needs {STANDIN_EVERY} seconds to dress again."
            ),
        }
    }
}

/// The sets. The order is saved nowhere, but the art's keys follow it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SetId {
    NightDoor,
    Sickroom,
    CallAnswer,
    Featherweight,
    CloseShave,
}

pub const SETS: usize = 5;

impl SetId {
    pub const ALL: [SetId; SETS] = [
        SetId::NightDoor,
        SetId::Sickroom,
        SetId::CallAnswer,
        SetId::Featherweight,
        SetId::CloseShave,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            SetId::NightDoor => "Night Door",
            SetId::Sickroom => "Sickroom Candles",
            SetId::CallAnswer => "Call and Answer",
            SetId::Featherweight => "Featherweight",
            SetId::CloseShave => "Close Shave",
        }
    }

    /// What it is for, in a few words.
    pub const fn about(self) -> &'static str {
        match self {
            SetId::NightDoor => "Stand between your friends and the dark.",
            SetId::Sickroom => "Mend, and get people up again.",
            SetId::CallAnswer => "Set it up, and let a friend finish it.",
            SetId::Featherweight => "Stay up as long as you can.",
            SetId::CloseShave => "Dodge late, strike at once.",
        }
    }

    pub const fn icon(self) -> &'static str {
        match self {
            SetId::NightDoor => "set_night_door",
            SetId::Sickroom => "set_sickroom_candles",
            SetId::CallAnswer => "set_call_and_answer",
            SetId::Featherweight => "set_featherweight",
            SetId::CloseShave => "set_close_shave",
        }
    }

    pub fn pieces(self) -> impl Iterator<Item = &'static Piece> {
        pieces().iter().filter(move |p| p.set == Some(self))
    }

    /// What two pieces, and what four pieces do.
    pub fn describe(self) -> [String; 2] {
        use fight::*;
        let tiles = PARTY / TILE;
        match self {
            SetId::NightDoor => [
                format!(
                    "Every {BELL_EVERY} seconds in a fight a shell grows round you and friends within {tiles} tiles."
                ),
                format!(
                    "Friends within {tiles} tiles take a third less, and you a part of that. A shell of \
                     yours that breaks throws back everyone round you."
                ),
            ],
            SetId::Sickroom => [
                format!(
                    "Hearthmend costs {MEND_CHEAPER}% less and mends friends within {tiles} tiles too, two thirds as much."
                ),
                format!(
                    "You revive twice as fast, and whoever you revive gets up in a shell with {REVIVE_MORE}% \
                     more health. A deadly blow leaves you standing, once in {} minutes.",
                    SAVE_EVERY / 60
                ),
            ],
            SetId::CallAnswer => [
                "Your abilities and charged blows limn foes: the next blow of a friend, or of another \
                 kind, does far more."
                    .to_owned(),
                format!(
                    "When a light of yours is struck out, your abilities come round {CUE_COOLDOWN} seconds \
                     sooner, and you and friends within {tiles} tiles get {CUE_PARTY} kindle."
                ),
            ],
            SetId::Featherweight => [
                format!(
                    "Every blow you land without touching the ground makes the next {LIFT_PCT}% harder, up \
                     to {}%.",
                    LIFT_PCT * i32::from(MAX_LIFT)
                ),
                format!(
                    "Coming down after {LIFT_BURST} such blows or more lets it all go in a burst round you."
                ),
            ],
            SetId::CloseShave => [
                format!(
                    "Dash through a blow or a shot: {SHAVE_KINDLE} kindle, and your next blow is a sure crit."
                ),
                format!(
                    "It also slows everyone within {} tiles for {SHAVE_SLOW} seconds.",
                    SHAVE_RADIUS / TILE
                ),
            ],
        }
    }
}

/// One named piece.
pub struct Piece {
    pub def: ItemDef,
    pub icon: &'static str,
    pub power: Power,
    pub set: Option<SetId>,
}

type Table = &'static [(Stat, i32)];

/// The item level the tables are written for, and from which on they hold in full
/// ([`forge_pct`]): Starhung's. (Daybright's tables follow the level curve from there, give or take a percent.)
pub const FULL_AT: u16 = 58;

/// First id of the named pieces.
pub const FIRST: DefId = 1701;

struct Row(
    &'static str,
    &'static str,
    EquipSlot,
    Option<WeaponClass>,
    (Slot, u16),
    Table,
    Power,
    Option<SetId>,
    &'static str,
);

use EquipSlot::{Back, Body, Head, Legs, Weapon};
use SetId::*;

/// Append only: the id is the place in the table.
#[rustfmt::skip]
const ROWS: [Row; 34] = [
    Row("The Other Hand", "gear_named_1701", Weapon, Some(ShortBlade), (Slot::Weapon, 81), &[(ATK, 14), (CRIT, 4)],
        Power::Shade, Some(CloseShave), "The guard is a glove. It has never been found empty."),
    Row("The Long Pause", "gear_named_1702", Weapon, Some(LongBlade), (Slot::Weapon, 82), &[(ATK, 25), (CRIT, 3)],
        Power::Pause, Some(NightDoor), "Whoever drew it last is still making up their mind."),
    Row("Cellar Door", "gear_named_1703", Weapon, Some(Hammer), (Slot::Weapon, 83), &[(ATK, 33), (DEF, 5)],
        Power::CellarDoor, Some(NightDoor), "It opens downwards. You go first."),
    Row("Arm's Length", "gear_named_1704", Weapon, Some(Spear), (Slot::Weapon, 84), &[(ATK, 25), (SPD, 3)],
        Power::ArmsLength, Some(Featherweight), "The notches are for measuring how near is too near."),
    Row("Small Print", "gear_named_1705", Weapon, Some(Dagger), (Slot::Weapon, 85), &[(ATK, 12), (CRIT, 6)],
        Power::SmallPrint, Some(CallAnswer), "Nobody reads it. Everybody signs."),
    Row("Round Trip", "gear_named_1706", Weapon, Some(Axe), (Slot::Weapon, 86), &[(ATK, 24), (CRIT, 2)],
        Power::RoundTrip, Some(CallAnswer), "Stamped on the shaft: valid for one day, there and back."),
    Row("Kind Regards", "gear_named_1707", Weapon, Some(Staff), (Slot::Weapon, 87), &[(ATK, 26), (HP, 18)],
        Power::KindRegards, Some(Sickroom), "The bell was for the sickroom. So is most of what it rings at."),
    Row("The Last Straw", "gear_named_1708", Weapon, Some(Scythe), (Slot::Weapon, 88), &[(ATK, 40), (CRIT, 4)],
        Power::LastStraw, Some(Sickroom), "It isn't heavy. Neither was the one before."),
    Row("Homesick", "gear_named_1709", Weapon, Some(Bow), (Slot::Weapon, 89), &[(ATK, 12), (CRIT, 6)],
        Power::Homesick, Some(Featherweight), "Sends everything away and wants it all back."),
    Row("Running Repairs", "gear_named_1710", Weapon, Some(Arbalest), (Slot::Weapon, 90), &[(ATK, 47), (CRIT, 3)],
        Power::RunningRepairs, Some(CloseShave), "Mended eleven times, always in a hurry."),
    Row("Knock-On Effect", "gear_named_1711", Weapon, Some(Sling), (Slot::Weapon, 91), &[(ATK, 26), (HP, 6)],
        Power::KnockOn, Some(Featherweight), "One thing leads to another. Stand clear of the other."),
    Row("Come-Along", "gear_named_1712", Weapon, Some(Wisplamp), (Slot::Weapon, 92), &[(ATK, 31)],
        Power::ComeAlong, Some(NightDoor), "It only wants to show you something. It is never far."),
    Row("Hand-Me-Down", "gear_named_1713", Weapon, Some(Spindle), (Slot::Weapon, 93), &[(ATK, 22), (CRIT, 6)],
        Power::HandMeDown, Some(CallAnswer), "Worn by six cousins, and it shows on all of them."),
    Row("Guest Fire", "gear_named_1714", Weapon, Some(Censer), (Slot::Weapon, 94), &[(ATK, 30), (HP, 12)],
        Power::GuestFire, Some(Sickroom), "There is always room for one more. Not for them."),
    Row("Keyhole Helm", "gear_named_1715", Head, None, (Slot::Headgear, 51), &[(DEF, 18), (HP, 28)],
        Power::Keyhole, Some(NightDoor), "You can see out. Nobody has got in yet."),
    Row("Doorkeeper's Coat", "gear_named_1716", Body, None, (Slot::Top, 50), &[(HP, 48), (DEF, 17)],
        Power::Doorkeeper, Some(NightDoor), "Not tonight."),
    Row("Heavy Welcome", "gear_named_1717", Legs, None, (Slot::Bottom, 33), &[(DEF, 15), (HP, 23)],
        Power::HeavyWelcome, Some(NightDoor), "Wipe your feet. On them, if need be."),
    Row("Matron's Cap", "gear_named_1718", Head, None, (Slot::Headgear, 52), &[(HP, 35), (DEF, 14)],
        Power::Matron, Some(Sickroom), "One spoon for you, and one for whoever is pulling a face."),
    Row("Nightwatch Blanket", "gear_named_1719", Back, None, (Slot::Cape, 32), &[(DASH, 24), (HP, 11)],
        Power::Blanket, Some(Sickroom), "Five more minutes, whatever is at the door."),
    Row("Lamplit Apron", "gear_named_1720", Body, None, (Slot::Top, 51), &[(HP, 52), (DEF, 15)],
        Power::Apron, Some(Sickroom), "There's a light in the pocket. It has your name on it."),
    Row("Prompter's Hat", "gear_named_1721", Head, None, (Slot::Headgear, 53), &[(DEF, 15), (HP, 26), (CRIT, 2)],
        Power::Prompter, Some(CallAnswer), "Knows everybody's lines, and when they should have come."),
    Row("Echo Waistcoat", "gear_named_1722", Body, None, (Slot::Top, 52), &[(HP, 44), (DEF, 16), (SPD, 3)],
        Power::EchoCoat, Some(CallAnswer), "Buttoned twice. Buttoned twice."),
    Row("Cue Cloak", "gear_named_1723", Back, None, (Slot::Cape, 33), &[(DASH, 27), (ATK, 2), (SPD, 8)],
        Power::CueCloak, Some(CallAnswer), "Cut from the curtain. It still knows when to rise."),
    Row("Stilt Breeches", "gear_named_1724", Legs, None, (Slot::Bottom, 34), &[(HP, 20), (DEF, 12), (SPD, 6)],
        Power::Stilts, Some(Featherweight), "The view is good. Stairs are an insult."),
    Row("Paper Wings", "gear_named_1725", Back, None, (Slot::Cape, 34), &[(DASH, 25), (SPD, 11), (ATK, 1)],
        Power::PaperWings, Some(Featherweight), "Folded from a letter that said: don't."),
    Row("Juggler's Cap", "gear_named_1726", Head, None, (Slot::Headgear, 54), &[(HP, 27), (DEF, 14), (CRIT, 3)],
        Power::Juggler, Some(Featherweight), "Three balls on springs. The fourth is whoever is nearest."),
    Row("Moth-Eaten Duster", "gear_named_1727", Body, None, (Slot::Top, 53), &[(HP, 42), (DEF, 15), (CRIT, 2)],
        Power::Duster, Some(CloseShave), "More hole than coat. Things pass through it, and so do you."),
    Row("Quick Goodbyes", "gear_named_1728", Legs, None, (Slot::Bottom, 35), &[(SPD, 9), (DEF, 11), (HP, 19)],
        Power::Goodbyes, Some(CloseShave), "Buckled for leaving. The tags say where from."),
    Row("Stand-In", "gear_named_1729", Back, None, (Slot::Cape, 35), &[(DASH, 28), (HP, 5), (SPD, 6)],
        Power::StandIn, Some(CloseShave), "A second coat on a hanger. It has been hit more often than you."),
    // Only in darker worlds (docs/DUSK.md); no set.
    Row("Candle Thief", "gear_named_1730", Head, None, (Slot::Headgear, 55), &[(HP, 28), (DEF, 15), (CRIT, 2)],
        Power::CandleThief, None, "Every one of these was somebody's last light. They can have them back later."),
    Row("Long Shadow", "gear_named_1731", Back, None, (Slot::Cape, 36), &[(DASH, 24), (HP, 10), (SPD, 6)],
        Power::LongShadow, None, "It is always late in the day where you stand."),
    Row("Yesterday's Coat", "gear_named_1732", Body, None, (Slot::Top, 54), &[(HP, 38), (DEF, 14)],
        Power::Yesterday, None, "One half remembers what the other half is about to do."),
    // Out of Old Fathom's beard (docs/OLD_FATHOM.md); no set either.
    Row("Deep Pockets", "gear_named_1733", Body, None, (Slot::Top, 55), &[(HP, 43), (DEF, 16)],
        Power::DeepPockets, None, "Finders keepers, for a moment."),
    Row("Owed and Paid", "gear_named_1734", Back, None, (Slot::Cape, 39), &[(DASH, 26), (SPD, 8)],
        Power::OwedAndPaid, None, "Itemised, countersigned, and long enough to keep the wind out."),
];

/// Their affixes are rolled as an Epic piece's, at the forge too: what is Legendary about them is what
/// they do.
pub const AFFIXES: Rarity = Rarity::Epic;

/// Combat level a piece asks for. (Any may turn up from the first act's end on.)
const REQ: u16 = 10;

/// Every named piece, by id.
pub fn pieces() -> &'static [Piece] {
    static P: OnceLock<Vec<Piece>> = OnceLock::new();
    P.get_or_init(|| {
        ROWS.iter()
            .enumerate()
            .map(
                |(i, Row(name, icon, slot, class, look, base, power, set, blurb))| Piece {
                    def: ItemDef {
                        id: FIRST + i as DefId,
                        name,
                        kind: ItemKind::Equip {
                            slot: *slot,
                            class: *class,
                        },
                        level_req: REQ,
                        base,
                        base_level: FULL_AT,
                        visual: Some(*look),
                        max_stack: 1,
                        blurb,
                    },
                    icon,
                    power: *power,
                    set: *set,
                },
            )
            .collect()
    })
}

pub fn of(id: DefId) -> Option<&'static Piece> {
    pieces().get(usize::from(id.checked_sub(FIRST)?))
}

/// The piece whose look this is.
pub fn of_look(slot: Slot, variant: u16) -> Option<&'static Piece> {
    pieces()
        .iter()
        .find(|p| p.def.visual == Some((slot, variant)))
}

/// How good the forge is at an item level, against its best tier (percent of what the level curve
/// alone would give): the named pieces go up with it, so none is ahead of its time.
const FORGE: [(u16, i32); 6] = [
    (1, 54),
    (14, 60),
    (30, 75),
    (44, 86),
    (50, 96),
    (FULL_AT, 100),
];

/// [`FORGE`] at the level a piece was *made* at (an upgrade is one level, as for all gear).
pub fn forge_pct(it: &Item) -> i32 {
    let l = it.ilvl.saturating_sub(u16::from(it.upgrades)).max(1);
    let next = FORGE.iter().position(|(at, _)| *at > l);
    match next {
        None => 100,
        Some(0) => FORGE[0].1,
        Some(i) => {
            let ((a, pa), (b, pb)) = (FORGE[i - 1], FORGE[i]);
            pa + (pb - pa) * i32::from(l - a) / i32::from(b - a)
        }
    }
}

/// A set of worn effects: whose pieces they are, ours or a friend's, is the caller's business.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Worn {
    powers: u64,
    sets: [u8; SETS],
}

impl Worn {
    /// From the item ids of what somebody wears (a friend's come in their profile).
    pub fn of(ids: impl Iterator<Item = DefId>) -> Self {
        let mut w = Self::default();
        for p in ids.filter_map(of) {
            let bit = 1u64 << (p.power as u64);
            if w.powers & bit != 0 {
                continue;
            }
            w.powers |= bit;
            if let Some(s) = p.set {
                w.sets[s as usize] += 1;
            }
        }
        w
    }

    pub fn has(&self, p: Power) -> bool {
        self.powers & (1 << (p as u64)) != 0
    }

    pub fn none(&self) -> bool {
        self.powers == 0
    }

    /// Pieces of `s` worn.
    pub fn count(&self, s: SetId) -> u8 {
        self.sets[s as usize]
    }

    pub fn two(&self, s: SetId) -> bool {
        self.count(s) >= 2
    }

    pub fn four(&self, s: SetId) -> bool {
        self.count(s) >= 4
    }
}

/// What of the worn effects is a plain bonus of the kind relics give.
pub fn bonuses(w: &Worn) -> Bonuses {
    let mut b = Bonuses::default();
    let mut add = |on: bool, kind, v| {
        if on {
            b.add(kind, v, None);
        }
    };
    add(
        w.has(Power::Matron),
        EffectKind::PotionHealPct,
        fight::MATRON_OWN,
    );
    add(
        w.two(SetId::Sickroom),
        EffectKind::MendCostPct,
        fight::MEND_CHEAPER,
    );
    add(w.four(SetId::Sickroom), EffectKind::ReviveSpeedPct, 100);
    add(
        w.four(SetId::Sickroom),
        EffectKind::CheatDeath,
        fight::SAVE_EVERY,
    );
    b.clamp()
}

/// The tooltip's lines on a piece: its effect, and its set (`worn`: what is worn now, to say how many
/// of the set that is).
pub fn lines(id: DefId, worn: Option<&Worn>) -> Vec<(String, bool)> {
    let Some(p) = of(id) else {
        return Vec::new();
    };
    let mut out = vec![(p.power.describe(), true)];
    if let Some(s) = p.set {
        let n = worn.map_or(0, |w| w.count(s));
        out.push((format!("Set: {} ({n} of 4 worn)", s.name()), n >= 2));
        for (need, words) in [2, 4].into_iter().zip(s.describe()) {
            out.push((format!("({need}) {words}"), n >= need));
        }
    }
    out
}

/// A fresh one, made at item level `ilvl`.
pub fn made(id: DefId, ilvl: u16, rng: &mut Rng) -> Option<Item> {
    of(id)?;
    let mut it = Item::new(id, 1);
    it.rarity = Rarity::Legendary;
    it.ilvl = ilvl.max(1);
    it.affixes = roll_affixes(AFFIXES, it.ilvl, |n| rng.below(n));
    Some(it)
}
