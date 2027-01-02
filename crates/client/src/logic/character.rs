//! Character data model: progression, bag, equipment, wardrobe, and the client-side save file.
//! The character belongs to the player and travels between worlds.
//!
//! Appearance is split from stats: the creator look (`appearance`) is the base, equipped items
//! show their part, and a per-slot wardrobe override can show any *owned* part (or hide the
//! slot) regardless of what is worn. Hair, face, skin and colours are free to change any time.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::Path;

use coop_protocol::{Appearance, EquipSlot, PartRef, Rarity, Rgba8, Slot};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::econ::CharEcon;
use super::inventory::Inventory;
use super::items::{
    DefId, Item, ItemKind, MoveUnlock, PotionEffect, RED_TONIC, def_for_part, item_def,
    part_variants,
};
use super::kit::progress::KitSave;
use super::kit::relic::{Bonuses, RelicError, can_wear};
use super::math::V2;
use super::quests::QuestSave;
use super::skills::effects::tree_bonuses;
use super::skills::migrate::{Legacy, OLD_DOUBLE_JUMP_LEVEL, OLD_WALL_JUMP_LEVEL, migrate};
use super::skills::{LevelUp, SkillSave, skills};
use super::stats::{CombatProfile, StatBlock, WeaponClass, base_stats};

/// 3: economy update (`econ`: title, bounties, buy-back, shop purchases; item `upgrades`).
/// 4: abilities and relics (`kit`: learned abilities, ability bar, worn relics, movement
/// unlocks). v3 saves load as-is (the kit defaults).
/// 5: use-based skills (`skills`: XP per skill, bought tree nodes) replace the single level,
/// level XP and attribute points; v1-v4 saves are converted (`skills::migrate`).
pub const SAVE_VERSION: u32 = 5;
/// Share of carried coins dropped on death, percent.
pub const DEATH_COIN_PCT: u32 = 10;
/// So many heaps of lost coins wait for their owner.
const FALLEN_KEPT: usize = 20;

/// Coins dropped at a death.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FallenCoins {
    pub zone: String,
    pub at: [f32; 2],
    pub coins: u32,
}

/// Appearance slots that are driven by equipment (and therefore by the wardrobe).
pub const GEAR_LOOK_SLOTS: [Slot; 5] = [
    Slot::Headgear,
    Slot::Top,
    Slot::Bottom,
    Slot::Cape,
    Slot::Weapon,
];

/// Secondary / trim dyes and pattern of a slot (see `PartRef`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DyeExt {
    pub dye2: Option<Rgba8>,
    pub dye3: Option<Rgba8>,
    pub pattern: u8,
}

/// Wardrobe override for one gear appearance slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Look {
    /// Show nothing in this slot.
    Hidden,
    /// Show this owned part variant.
    Part(u16),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EquipError {
    NoItem,
    NotEquippable,
    /// Needs a skill (name) at a level (`Combat` for combat level).
    Requires(String, u16),
}

impl std::fmt::Display for EquipError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EquipError::NoItem => write!(f, "nothing there"),
            EquipError::NotEquippable => write!(f, "can't equip that"),
            EquipError::Requires(what, l) => write!(f, "requires {what} {l}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Character {
    pub name: String,
    /// Base look chosen in the creator (also the "under-layer" when a gear slot is empty).
    pub appearance: Appearance,
    /// Use-based skills: XP per skill and bought tree nodes (save v5).
    pub skills: SkillSave,
    pub coins: u32,
    pub bag: Inventory,
    pub equipment: BTreeMap<EquipSlot, Item>,
    /// Per-slot cosmetic override.
    pub wardrobe: BTreeMap<Slot, Look>,
    /// Gear parts unlocked for the wardrobe (by owning an item that shows them).
    pub owned_looks: BTreeSet<(Slot, u16)>,
    /// Per-slot dye that also applies to gear/wardrobe parts.
    pub dyes: BTreeMap<Slot, Rgba8>,
    /// Per-slot secondary / trim dyes and pattern, applied like `dyes` (cosmetics update, a
    /// defaulted field within save v5).
    pub dye_ext: BTreeMap<Slot, DyeExt>,
    /// Economy state: title, bounties, buy-back list, today's shop purchases (save v3).
    pub econ: CharEcon,
    /// Bosses this character has defeated (`enemies.json` kind keys). Added within save v3:
    /// older saves load with none; older games ignore it.
    pub bosses_defeated: BTreeSet<String>,
    /// Abilities, ability bar, worn relics, movement unlocks (save v4).
    pub kit: KitSave,
    /// Quests, story flags, NPC talks (added within save v5 with a default: older saves load
    /// without quests and are placed in the story on their first session; `logic/quests`).
    pub quests: QuestSave,
    /// Professions: node harvest times, lifetime gathered / crafted counts. A defaulted field
    /// within save v5 (older saves load with none; their new skills start at level 1).
    pub prof: crate::logic::prof::ProfSave,
    /// Co-op: unfinished trades (journal) and world events paid (a defaulted field within save
    /// v5, added with protocol v14; older saves load with none).
    pub coop: crate::logic::party::CoopSave,
    /// The Sounding (endgame): deepest fathoms, the run rewards were last paid in. A defaulted
    /// field within save v5 (older saves load with none).
    pub sounding: crate::logic::sounding::SoundingSave,
    /// Onboarding hints already shown (`logic/hints.rs`). A defaulted field within save v5
    /// (older saves load with none seen).
    pub hints: crate::logic::hints::HintSave,
    /// Lantern Trials: seals, best runs, runs paid, today's and this week's first clears. A
    /// defaulted field within save v5 (older saves load with none).
    pub trials: crate::logic::trials::TrialSave,
    /// Lodgings: furnishings owned, the room's arrangement, the door, the guest book. A
    /// defaulted field within save v5 (older saves load with the starter room).
    pub lodging: crate::logic::lodging::LodgingSave,
    /// Daily and weekly challenges: the sets and how far they are. A defaulted field within
    /// save v5 (older saves load with none).
    pub challenges: crate::logic::challenges::CharChallenges,
    /// Instruments, sheets and tunes (`logic/music`). A defaulted field within save v5 (older
    /// saves load with none).
    pub music: crate::logic::music::MusicSave,
    /// Mini-bosses this character has beaten (kind key: how often; the first win brings the reward)
    /// and met (struck, or seen fighting: they are on the map). Defaulted fields within save v5
    /// (older saves load with none).
    pub minis_beaten: BTreeMap<String, u32>,
    pub minis_met: BTreeSet<String>,
    /// Once-only rewards that found no room while the bag had a limit (an older save); handed over
    /// on the next tick ([`Character::take_owed`]). A defaulted field within save v5.
    pub minis_owed: Vec<Item>,
    /// Coins of ours in Old Tollbar's box: out of the purse, not lost. Saved with it, so a session that
    /// ends in the middle of the fight, however, costs nothing ([`Character::take_toll_back`]).
    pub toll_held: u32,
    /// Coins lying where this character fell, until they are fetched. A defaulted field within save v5.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fallen: Vec<FallenCoins>,
    /// Named gear: the luck at each source, and what this character has had. A defaulted field
    /// within save v5 (older saves load with none).
    #[serde(skip_serializing_if = "crate::logic::named::source::NamedSave::is_empty")]
    pub named: crate::logic::named::source::NamedSave,
    /// Old Fathom: wins, fights settled, what it gave back. A defaulted field within save v5 (older
    /// saves load with none).
    #[serde(skip_serializing_if = "crate::logic::giant::GiantSave::is_empty")]
    pub giant: crate::logic::giant::GiantSave,
    /// The Dead Mile (docs/LAMP_CART.md).
    #[serde(skip_serializing_if = "crate::logic::haul::HaulSave::is_empty")]
    pub haul: crate::logic::haul::HaulSave,
    /// Lamps of one's own (docs/OWN_LAMPS.md).
    #[serde(skip_serializing_if = "crate::logic::lamps::LampSave::is_empty")]
    pub lamps: crate::logic::lamps::LampSave,
    /// The afterlit bosses it has beaten (docs/REMATCHES.md).
    #[serde(skip_serializing_if = "crate::logic::afterlight::AfterlitSave::is_empty")]
    pub afterlit: crate::logic::afterlight::AfterlitSave,
    /// How dark this character's own world is, the one played alone (docs/DUSK.md).
    #[serde(skip_serializing_if = "usual")]
    pub dusk: u8,
    /// The deed shown under the tracked quest (`logic/deeds`). A defaulted field within save v5.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deed: Option<String>,
    /// The last moves between this save and the account's. A defaulted field within save v5
    /// (older saves load with none).
    #[serde(skip_serializing_if = "crate::logic::ledger::CharLog::is_empty")]
    pub ledger: crate::logic::ledger::CharLog,
    /// Friendly duels fought to an end, and won. A defaulted field within save v5 (older saves load
    /// with none).
    #[serde(skip_serializing_if = "crate::logic::duel::Tally::is_empty")]
    pub duels: crate::logic::duel::Tally,
    /// Treasure charts followed, and the caches one had a share of (docs/CHARTS.md).
    #[serde(skip_serializing_if = "crate::logic::charts::ChartBook::is_empty")]
    pub charts: crate::logic::charts::ChartBook,
}

/// Result of using a kit item (Lorestone, movement unlock) from the bag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KitUse {
    Learned(String),
    AlreadyKnown(String),
    Unlocked(MoveUnlock),
    AlreadyUnlocked(MoveUnlock),
}

impl Default for Character {
    fn default() -> Self {
        Self::new("Wanderer")
    }
}

/// The usual world, like in every save from before there were others.
fn usual(dusk: &u8) -> bool {
    *dusk == 0
}

impl Character {
    /// Records a boss kill; returns true the first time (first-kill reward).
    pub fn record_boss_defeat(&mut self, boss: &str) -> bool {
        self.bosses_defeated.insert(boss.to_owned())
    }

    pub fn new(name: impl Into<String>) -> Self {
        let mut c = Self {
            name: name.into(),
            appearance: Appearance::default(),
            skills: SkillSave::default(),
            coins: 0,
            bag: Inventory::default(),
            equipment: BTreeMap::new(),
            wardrobe: BTreeMap::new(),
            dye_ext: BTreeMap::new(),
            owned_looks: BTreeSet::new(),
            dyes: BTreeMap::new(),
            econ: CharEcon::default(),
            bosses_defeated: BTreeSet::new(),
            kit: KitSave::default(),
            quests: QuestSave::default(),
            prof: crate::logic::prof::ProfSave::default(),
            coop: crate::logic::party::CoopSave::default(),
            sounding: crate::logic::sounding::SoundingSave::default(),
            hints: crate::logic::hints::HintSave::default(),
            trials: crate::logic::trials::TrialSave::default(),
            lodging: crate::logic::lodging::LodgingSave::default(),
            challenges: crate::logic::challenges::CharChallenges::default(),
            music: crate::logic::music::MusicSave::default(),
            minis_beaten: BTreeMap::new(),
            minis_met: BTreeSet::new(),
            minis_owed: Vec::new(),
            toll_held: 0,
            fallen: Vec::new(),
            named: crate::logic::named::source::NamedSave::default(),
            giant: crate::logic::giant::GiantSave::default(),
            haul: crate::logic::haul::HaulSave::default(),
            lamps: crate::logic::lamps::LampSave::default(),
            afterlit: Default::default(),
            dusk: 0,
            deed: None,
            ledger: crate::logic::ledger::CharLog::default(),
            duels: crate::logic::duel::Tally::default(),
            charts: Default::default(),
        };
        for def in [101, 301, 401] {
            let it = Item::new(def, 1);
            c.unlock_look(&it);
            if let Some(slot) = it.def().and_then(|d| d.equip_slot()) {
                c.equipment.insert(slot, it);
            }
        }
        let _ = c.bag.add(Item::new(RED_TONIC, 3));
        // Starting appearance parts are always owned.
        for slot in GEAR_LOOK_SLOTS {
            if let Some(p) = c.appearance.get(slot) {
                c.owned_looks.insert((slot, p.id));
            }
        }
        c
    }

    // -- stats ----------------------------------------------------------------------------------

    pub fn stats(&self) -> StatBlock {
        self.equipment
            .values()
            .fold(base_stats(), |acc, it| acc + it.stats())
            + self.bonuses().stats
    }

    /// Class of the wielded weapon (none = unarmed).
    pub fn wielded(&self) -> Option<WeaponClass> {
        self.equipment
            .get(&EquipSlot::Weapon)
            .and_then(|w| w.def())
            .and_then(|d| d.weapon_class())
    }

    /// Worn relics, the twists of worn mini-boss gear, plus bought skill-tree nodes (weapon trees only for the wielded class):
    /// everything the kit, stats, loot, shop and forge read.
    pub fn bonuses(&self) -> Bonuses {
        self.kit
            .bonuses()
            .merged(&tree_bonuses(&self.skills, self.wielded()))
            .merged(&super::mini_gear::twists(self.equipment.values()))
            .merged(&super::named::bonuses(&self.named_worn()))
    }

    /// The named pieces worn (docs/NAMED_GEAR.md).
    pub fn named_worn(&self) -> super::named::Worn {
        super::named::Worn::of(self.equipment.values().map(|it| it.def))
    }

    /// Skill-tree bonuses alone.
    pub fn tree_bonuses(&self) -> Bonuses {
        tree_bonuses(&self.skills, self.wielded())
    }

    // -- skills ---------------------------------------------------------------------------------

    /// The one number for enemy/loot scaling, the merchant and other players.
    pub fn combat_level(&self) -> u16 {
        self.skills.combat_level()
    }

    /// Sum of every skill's level (relic slots, the summary).
    pub fn total_level(&self) -> u32 {
        self.skills.total_level()
    }

    pub fn skill_level(&self, id: &str) -> u16 {
        self.skills.level(id)
    }

    /// Level of the skill that trains the wielded weapon (1 unarmed).
    pub fn weapon_skill_level(&self) -> u16 {
        self.wielded()
            .map_or(1, |c| self.skills.level(&skills().weapon_skill(c).id))
    }

    /// Adds skill XP (plus the tree's own XP bonus); returns the level-up. Abilities a new
    /// level can't grant by itself (nodes are bought), so nothing else changes here.
    pub fn add_skill_xp(&mut self, id: &str, xp: u32) -> Option<LevelUp> {
        let bonus = self
            .tree_bonuses()
            .skill_xp_pct
            .get(id)
            .copied()
            .unwrap_or(0)
            .max(0) as u32;
        self.skills.add_xp(id, xp * (100 + bonus) / 100)
    }

    /// Buys a rank of a tree node; abilities/unlocks follow at once.
    pub fn buy_node(&mut self, skill: &str, node: &str) -> Result<u8, super::skills::BuyError> {
        let r = self.skills.buy(skill, node)?;
        self.sync_kit();
        Ok(r)
    }

    /// Free respec of one tree. Relics beyond the slots never change (slots follow total level).
    pub fn respec(&mut self, skill: &str) -> u32 {
        let n = self.skills.respec(skill);
        self.sync_kit();
        n
    }

    // -- kit (abilities, relics, movement) ------------------------------------------------------

    /// Applies tree-granted abilities to the kit (new ones go on an empty bar slot; ones a
    /// respec took away leave the bar). Returns the names of newly granted abilities.
    pub fn sync_kit(&mut self) -> Vec<String> {
        let granted = self.tree_bonuses().abilities;
        self.kit.set_granted(&granted)
    }

    pub fn relic_slots(&self) -> usize {
        skills().relic_slots(self.total_level())
    }

    pub fn has_wall_jump(&self) -> bool {
        self.kit.moves.wall_jump || self.bonuses().wall_jump > 0
    }

    pub fn has_double_jump(&self) -> bool {
        self.kit.moves.double_jump || self.bonuses().double_jump > 0
    }

    /// Wears the relic in bag slot `index`.
    pub fn wear_relic(&mut self, index: usize) -> Result<(), RelicError> {
        let item = self.bag.get(index).ok_or(RelicError::NotARelic)?;
        let Some(ItemKind::Relic(num)) = item.def().map(|d| d.kind) else {
            return Err(RelicError::NotARelic);
        };
        can_wear(
            &self.kit.relic_nums(),
            num,
            self.relic_slots(),
            self.combat_level(),
        )?;
        let item = self.bag.take(index).ok_or(RelicError::NotARelic)?;
        self.kit.relics.push(item);
        Ok(())
    }

    /// Takes off worn relic `i` (back into the bag).
    pub fn remove_relic(&mut self, i: usize) -> Result<(), EquipError> {
        if i >= self.kit.relics.len() {
            return Err(EquipError::NoItem);
        }
        let item = self.kit.relics.remove(i);
        self.bag.add(item).map_err(|_| EquipError::NoItem)
    }

    /// Uses a Lorestone / movement unlock from bag slot `index` (consumed only if it taught
    /// something).
    pub fn use_kit_item(&mut self, index: usize) -> Option<KitUse> {
        let kind = self.bag.get(index)?.def()?.kind;
        let out = match kind {
            ItemKind::Lorestone(n) => {
                let a = super::kit::kit().ability_by_num(n)?;
                if self.kit.learn(&a.id) {
                    KitUse::Learned(a.name.clone())
                } else {
                    return Some(KitUse::AlreadyKnown(a.name.clone()));
                }
            }
            ItemKind::Unlock(m) => {
                let flag = match m {
                    MoveUnlock::WallJump => &mut self.kit.moves.wall_jump,
                    MoveUnlock::DoubleJump => &mut self.kit.moves.double_jump,
                };
                if *flag {
                    return Some(KitUse::AlreadyUnlocked(m));
                }
                *flag = true;
                KitUse::Unlocked(m)
            }
            _ => return None,
        };
        self.bag.take_one(index);
        Some(out)
    }

    pub fn combat(&self) -> CombatProfile {
        CombatProfile::new(&self.stats(), self.wielded()).with_bonuses(&self.bonuses())
    }

    /// Coins into the purse. (A full one stays full.)
    pub fn earn(&mut self, coins: u32) {
        self.coins = self.coins.saturating_add(coins);
    }

    /// Coins lost on death (the caller drops them in the world to be picked up again).
    pub fn apply_death_penalty(&mut self) -> u32 {
        let lost = (u64::from(self.coins) * u64::from(DEATH_COIN_PCT)).div_ceil(100);
        let lost = lost.min(u64::from(self.coins)) as u32;
        self.coins -= lost;
        lost
    }

    /// Notes that `coins` lie at `at` in `zone`. Of very many such places the oldest is forgotten.
    pub fn coins_fell(&mut self, zone: &str, at: V2, coins: u32) {
        if self.fallen.len() >= FALLEN_KEPT {
            self.fallen.remove(0);
        }
        self.fallen.push(FallenCoins {
            zone: zone.to_owned(),
            at: at.arr(),
            coins,
        });
    }

    /// Fetches `coins` that lay in `zone`: back in the purse, as many as were lost.
    pub fn fetch_fallen(&mut self, zone: &str, coins: u32) {
        let at = (self.fallen.iter()).position(|f| f.zone == zone && f.coins == coins);
        if let Some(i) = at {
            self.fallen.remove(i);
            self.coins = self.coins.saturating_add(coins);
        }
    }

    // -- items ----------------------------------------------------------------------------------

    pub(super) fn unlock_look(&mut self, item: &Item) {
        if let Some(v) = item.def().and_then(|d| d.visual) {
            self.owned_looks.insert(v);
        }
        if super::named::of(item.def).is_some() {
            // (Found, given or traded: its source brings the others first.)
            self.named.had.insert(item.def);
        }
    }

    /// Picks up an item into the bag; unlocks its look for the wardrobe.
    pub fn add_item(&mut self, item: Item) -> Result<(), Item> {
        let look = item.clone();
        self.bag.add(item)?;
        self.unlock_look(&look);
        Ok(())
    }

    /// `n` coins go from the purse into the toll box.
    pub fn pay_toll(&mut self, n: u32) {
        let n = n.min(self.coins);
        self.coins -= n;
        self.toll_held = self.toll_held.saturating_add(n);
    }

    /// What the toll box holds goes back into the purse: how much.
    pub fn take_toll_back(&mut self) -> u32 {
        let n = std::mem::take(&mut self.toll_held);
        self.coins = self.coins.saturating_add(n);
        n
    }

    /// Puts what is owed ([`Self::minis_owed`]) into the bag; what went in.
    pub fn take_owed(&mut self) -> Vec<Item> {
        let mut got = Vec::new();
        for it in std::mem::take(&mut self.minis_owed) {
            match self.add_item(it.clone()) {
                Ok(()) => got.push(it),
                Err(it) => self.minis_owed.push(it),
            }
        }
        got
    }

    /// What an item asks for: `(what, level, met)`, none without a requirement. Gear asks for
    /// Combat level (with one base item per weapon class, a weapon-skill gate would lock a
    /// class away before it could be trained; the weapon skill is what makes it strong).
    pub fn requirement(&self, def: &super::items::ItemDef) -> Option<(String, u16, bool)> {
        (def.level_req > 1).then(|| {
            (
                "Combat level".to_owned(),
                def.level_req,
                self.combat_level() >= def.level_req,
            )
        })
    }

    pub fn can_equip(&self, item: &Item) -> Result<EquipSlot, EquipError> {
        let def = item.def().ok_or(EquipError::NoItem)?;
        let slot = def.equip_slot().ok_or(EquipError::NotEquippable)?;
        if let Some((what, l, false)) = self.requirement(def) {
            return Err(EquipError::Requires(what, l));
        }
        Ok(slot)
    }

    /// Equips the bag item at `index`; the previously worn item takes its bag slot.
    pub fn equip(&mut self, index: usize) -> Result<EquipSlot, EquipError> {
        let item = self.bag.get(index).ok_or(EquipError::NoItem)?;
        let slot = self.can_equip(item)?;
        let item = self.bag.take(index).ok_or(EquipError::NoItem)?;
        self.unlock_look(&item);
        if let Some(old) = self.equipment.insert(slot, item) {
            let _ = self.bag.put_at(index, old);
        }
        Ok(slot)
    }

    pub fn unequip(&mut self, slot: EquipSlot) -> Result<(), EquipError> {
        let item = self.equipment.remove(&slot).ok_or(EquipError::NoItem)?;
        self.bag.add(item).map_err(|_| EquipError::NoItem)
    }

    /// Consumes one potion from bag slot `index`, returning its effect.
    pub fn use_item(&mut self, index: usize) -> Option<PotionEffect> {
        let effect = match self.bag.get(index)?.def()?.kind {
            ItemKind::Potion(e) => e,
            _ => return None,
        };
        self.bag.take_one(index);
        Some(effect)
    }

    /// Bag slot of the potion the quick-use key drinks: the smallest healing potion.
    pub fn quick_potion_slot(&self) -> Option<usize> {
        self.bag
            .iter()
            .filter_map(|(i, it)| match it.def()?.kind {
                ItemKind::Potion(PotionEffect::Heal(p)) => Some((p, i)),
                _ => None,
            })
            .min()
            .map(|(_, i)| i)
    }

    pub fn healing_potions(&self) -> u32 {
        self.bag
            .iter()
            .filter(|(_, it)| {
                it.def()
                    .is_some_and(|d| matches!(d.kind, ItemKind::Potion(PotionEffect::Heal(_))))
            })
            .map(|(_, it)| u32::from(it.count))
            .sum()
    }

    // -- appearance -----------------------------------------------------------------------------

    /// Whether the character may show `variant` in `slot`: free catalogue parts always, gear
    /// looks once owned, earned / bought cosmetics once unlocked (shared by the account through
    /// `Account::sync_character`).
    pub fn owns_look(&self, slot: Slot, variant: u16) -> bool {
        if self.owned_looks.contains(&(slot, variant)) {
            return true;
        }
        let cat = super::cosmetic_catalog::catalog();
        match cat.item(slot, variant) {
            Some(it) => it.source.kind == super::cosmetic_catalog::SourceKind::Free,
            // Not in the catalogue (old data / placeholders): non-gear slots stay free.
            None => !GEAR_LOOK_SLOTS.contains(&slot),
        }
    }

    /// Variants the wardrobe/creator may pick for `slot` (owned only). Weapon looks are limited
    /// to skins of the wielded weapon's class, so a look never lies about the reach.
    pub fn look_options(&self, slot: Slot, available: u16) -> Vec<u16> {
        let cat_n = super::cosmetic_catalog::catalog().variants(slot);
        let n = available.max(part_variants(slot)).max(cat_n);
        let class = (slot == Slot::Weapon).then(|| self.wielded()).flatten();
        (1..=n)
            .filter(|v| self.owns_look(slot, *v))
            .filter(|v| {
                class.is_none_or(|c| super::cosmetic_catalog::weapon_variant_class(*v) == Some(c))
            })
            .collect()
    }

    pub fn set_look(&mut self, slot: Slot, look: Option<Look>) -> bool {
        match look {
            Some(Look::Part(v)) if !self.owns_look(slot, v) => false,
            Some(l) if GEAR_LOOK_SLOTS.contains(&slot) => {
                self.wardrobe.insert(slot, l);
                true
            }
            Some(_) => false,
            None => {
                self.wardrobe.remove(&slot);
                true
            }
        }
    }

    /// The wardrobe's look for `slot`, if it shows now. One picked for another kind of weapon waits
    /// until that kind is in the hand again: a blade's look never covers a bow.
    pub fn look_on(&self, slot: Slot) -> Option<Look> {
        let look = self.wardrobe.get(&slot).copied()?;
        if let (Slot::Weapon, Look::Part(v), Some(class)) = (slot, look, self.wielded())
            && super::cosmetic_catalog::weapon_variant_class(v) != Some(class)
        {
            return None;
        }
        Some(look)
    }

    /// Why what is worn in `slot` can't be seen on the character, if it can't: a look of the wardrobe
    /// lies over it, or hides it.
    pub fn covered(&self, slot: EquipSlot) -> Option<String> {
        let (at, drawn) = self.equipment.get(&slot)?.def()?.visual?;
        match self.look_on(at)? {
            Look::Part(v) if v == drawn => None,
            Look::Part(v) => {
                let look = super::cosmetic_catalog::catalog().item(at, v);
                let look = look.map_or("another look", |l| &l.name);
                Some(format!("It doesn't show: your wardrobe has {look} there"))
            }
            Look::Hidden => Some("It doesn't show: your wardrobe hides it".to_owned()),
        }
    }

    /// Appearance as other players see it: base look, then equipped items, then wardrobe.
    pub fn effective_appearance(&self) -> Appearance {
        let mut a = self.appearance.clone();
        for item in self.equipment.values() {
            if let Some((slot, variant)) = item.def().and_then(|d| d.visual) {
                a.set(slot, Some(PartRef::new(variant, self.tint(slot))));
            }
        }
        for &slot in self.wardrobe.keys() {
            match self.look_on(slot) {
                Some(Look::Hidden) => a.set(slot, None),
                Some(Look::Part(v)) => a.set(slot, Some(PartRef::new(v, self.tint(slot)))),
                None => {}
            }
        }
        for (&slot, ext) in &self.dye_ext {
            if let Some(mut p) = a.get(slot) {
                p.dye2 = ext.dye2;
                p.dye3 = ext.dye3;
                p.pattern = ext.pattern;
                a.set(slot, Some(p));
            }
        }
        a
    }

    /// Sets the secondary / trim dyes and pattern of `slot` (whatever part is shown there).
    pub fn set_dye_ext(&mut self, slot: Slot, ext: DyeExt) {
        if ext == DyeExt::default() {
            self.dye_ext.remove(&slot);
        } else {
            self.dye_ext.insert(slot, ext);
        }
    }

    pub fn dye_ext(&self, slot: Slot) -> DyeExt {
        self.dye_ext.get(&slot).copied().unwrap_or_default()
    }

    /// Dye of `slot` (explicit dye, else the base part's tint).
    pub fn tint(&self, slot: Slot) -> Rgba8 {
        self.dyes
            .get(&slot)
            .copied()
            .unwrap_or_else(|| tint_of(&self.appearance, slot))
    }

    /// Sets the dye of `slot`; applies to whatever part ends up shown there.
    pub fn set_tint(&mut self, slot: Slot, tint: Rgba8) {
        if let Some(mut p) = self.appearance.get(slot) {
            p.tint = tint;
            self.appearance.set(slot, Some(p));
        }
        self.dyes.insert(slot, tint);
    }

    // -- save -----------------------------------------------------------------------------------

    /// Restores invariants after loading (unknown items dropped, ranges clamped).
    pub fn sanitize(&mut self) {
        self.appearance.sanitize();
        self.ledger.sanitize();
        self.skills.sanitize();
        self.equipment
            .retain(|slot, it| it.def().and_then(|d| d.equip_slot()) == Some(*slot));
        self.wardrobe
            .retain(|slot, _| GEAR_LOOK_SLOTS.contains(slot));
        let items: Vec<Item> = self
            .equipment
            .values()
            .cloned()
            .chain(self.bag.iter().map(|(_, i)| i.clone()))
            .collect();
        for it in &items {
            self.unlock_look(it);
        }
        for slot in GEAR_LOOK_SLOTS {
            if let Some(p) = self.appearance.get(slot) {
                self.owned_looks.insert((slot, p.id));
            }
        }
        // Kit: level unlocks, unknown entries dropped, relics beyond the slots back to the bag
        // (kept worn if it won't have them, so nothing is ever lost).
        let granted = self.tree_bonuses().abilities;
        let slots = self.relic_slots();
        for it in self.kit.sanitize(&granted, slots) {
            if let Err(it) = self.bag.add(it) {
                self.kit.relics.push(it);
            }
        }
    }

    pub fn to_json(&self) -> String {
        self.clone().into_json()
    }

    fn into_json(self) -> String {
        serde_json::to_string_pretty(&SaveFile {
            version: SAVE_VERSION,
            character: self,
        })
        .expect("character serialises")
    }

    pub fn from_json(s: &str) -> Result<Self, SaveError> {
        let v: Value = serde_json::from_str(s)?;
        let version = v.get("version").and_then(Value::as_u64).unwrap_or(1) as u32;
        if version > SAVE_VERSION {
            return Err(SaveError::TooNew(version));
        }
        let ch = v.get("character").cloned().unwrap_or(Value::Null);
        let mut c = match version {
            0 | 1 => migrate_v1(ch)?,
            // v2 -> v3 -> v4 only added fields (`econ`, item `upgrades`, `kit`), which default;
            // v4 -> v5 replaced the level with skills.
            2..=4 => migrate_v4(ch)?,
            _ => serde_json::from_value(ch)?,
        };
        c.sanitize();
        Ok(c)
    }

    /// Save version of a JSON save (1 if missing), for the "migrated" log line.
    pub fn save_version_of(s: &str) -> Option<u32> {
        let v: Value = serde_json::from_str(s).ok()?;
        Some(v.get("version").and_then(Value::as_u64).unwrap_or(1) as u32)
    }

    /// Writes atomically (temp file + rename) so a crash can't corrupt the save.
    pub fn save_to(&self, path: &Path) -> Result<(), SaveError> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        // Temp file + fsync + rename; the previous save is kept as `.bak`.
        super::savefile::write_atomic(path, &self.to_json())?;
        Ok(())
    }

    /// [`Self::save_to`] on the background writer (`savefile::write_atomic_soon`): for
    /// frequent saves (kills, pickups); a later synchronous save or load waits for it.
    pub fn save_to_soon(&self, path: &Path) {
        let me = self.clone();
        super::savefile::write_atomic_soon(path, move || me.into_json());
    }

    /// Loads a save; a corrupt or empty file falls back to its `.bak` (the previous save).
    /// A save from a newer game version is refused, never replaced by its backup.
    pub fn load_from(path: &Path) -> Result<Self, SaveError> {
        let (c, from_backup) = super::savefile::read_with_backup(path, Self::from_json, |e| {
            matches!(e, SaveError::TooNew(_))
        })?;
        if from_backup {
            eprintln!(
                "[save] {} was unreadable; loaded its backup",
                path.display()
            );
        }
        Ok(c)
    }
}

/// The pre-skills progression fields of a v1-v4 save.
#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(default)]
struct OldAttributes {
    might: u16,
    vigor: u16,
    agility: u16,
}

/// XP the old single level needed to go from `level` to `level + 1` (v4 balance data).
fn old_xp_to_next(level: u16) -> u32 {
    let l = u32::from(level.max(1));
    30 + 12 * l * l
}

/// Converts the old level / XP / attributes into skills (`skills::migrate`) and keeps the
/// movement unlocks the old level had given.
fn apply_legacy(c: &mut Character, level: u16, xp: u32, attrs: OldAttributes) {
    let level = level.clamp(1, skills().max_level);
    c.skills = migrate(&Legacy {
        level,
        xp,
        xp_to_next: old_xp_to_next(level),
        might: attrs.might,
        vigor: attrs.vigor,
        agility: attrs.agility,
        weapon: c.wielded(),
    });
    if level >= OLD_WALL_JUMP_LEVEL {
        c.kit.moves.wall_jump = true;
    }
    if level >= OLD_DOUBLE_JUMP_LEVEL {
        c.kit.moves.double_jump = true;
    }
}

/// Version 2-4 saves: everything as today except `level`, `xp`, `attributes`, `points`.
fn migrate_v4(mut v: Value) -> Result<Character, SaveError> {
    let take = |v: &mut Value, k: &str| v.as_object_mut().and_then(|o| o.remove(k));
    let level = take(&mut v, "level")
        .and_then(|x| x.as_u64())
        .unwrap_or(1)
        .clamp(1, 50) as u16;
    let xp = take(&mut v, "xp").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
    let attrs: OldAttributes = take(&mut v, "attributes")
        .and_then(|a| serde_json::from_value(a).ok())
        .unwrap_or_default();
    take(&mut v, "points");
    let mut c: Character = serde_json::from_value(v)?;
    apply_legacy(&mut c, level, xp, attrs);
    Ok(c)
}

fn tint_of(base: &Appearance, slot: Slot) -> Rgba8 {
    base.get(slot).map_or(Rgba8::WHITE, |p| p.tint)
}

#[derive(Serialize)]
struct SaveFile {
    version: u32,
    character: Character,
}

/// Version-1 saves: `inventory` was a list of `{def, rarity, level}` with an 8-item placeholder
/// catalogue, and `equipment` mapped slots to the same shape.
fn migrate_v1(v: Value) -> Result<Character, SaveError> {
    #[derive(Deserialize)]
    struct OldItem {
        def: u16,
        #[serde(default)]
        rarity: Rarity,
        #[serde(default)]
        level: u16,
    }
    #[derive(Deserialize)]
    struct Old {
        #[serde(default)]
        name: Option<String>,
        #[serde(default)]
        appearance: Option<Appearance>,
        #[serde(default)]
        level: Option<u16>,
        #[serde(default)]
        xp: u32,
        #[serde(default)]
        inventory: Vec<OldItem>,
        #[serde(default)]
        equipment: BTreeMap<EquipSlot, OldItem>,
    }
    fn convert(o: &OldItem) -> Option<Item> {
        // Old placeholder ids -> new catalogue.
        let def: DefId = match o.def {
            1 => 101,
            2 => 102,
            3 => 201,
            4 => 204,
            5 => 302,
            6 => 402,
            7 => 501,
            8 => 601,
            _ => return None,
        };
        item_def(def)?;
        let mut it = Item::new(def, 1);
        it.rarity = o.rarity.min(Rarity::Epic);
        it.ilvl = o.level.max(1);
        Some(it)
    }
    let old: Old = serde_json::from_value(v)?;
    let mut c = Character::new(old.name.unwrap_or_else(|| "Wanderer".to_owned()));
    if let Some(a) = old.appearance {
        c.appearance = a;
    }
    let level = old.level.unwrap_or(1).max(1);
    c.equipment.clear();
    for (slot, o) in &old.equipment {
        if let Some(it) =
            convert(o).filter(|it| it.def().and_then(|d| d.equip_slot()) == Some(*slot))
        {
            c.equipment.insert(*slot, it);
        }
    }
    for o in &old.inventory {
        if let Some(it) = convert(o) {
            let _ = c.bag.add(it);
        }
    }
    // v1 had no attributes (its points were unspent).
    apply_legacy(&mut c, level, old.xp, OldAttributes::default());
    Ok(c)
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("io: {0}")]
    Io(#[from] io::Error),
    #[error("parse: {0}")]
    Parse(#[from] serde_json::Error),
    #[error("save version {0} is newer than this game supports")]
    TooNew(u32),
}

/// The gear that shows a given part.
pub fn item_for_look(slot: Slot, variant: u16) -> Option<&'static str> {
    def_for_part(slot, variant).map(|d| d.name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::items::{EMBER_ELIXIR, HEARTY_DRAUGHT};
    use crate::logic::stats::Stat;

    #[test]
    fn starter_kit() {
        let c = Character::new("Ada");
        assert_eq!(c.equipment.len(), 3);
        assert!(c.combat().weapon.reach >= 1.0);
        assert_eq!(c.healing_potions(), 3);
        assert!(c.owns_look(Slot::Weapon, 1));
        assert!(!c.owns_look(Slot::Headgear, 5));
        assert!(c.owns_look(Slot::Hair, 9), "hair is always free");
    }

    /// Raises the combat skills so Combat level is `level`.
    fn combat_at(c: &mut Character, level: u16) {
        let xp = skills().xp_for_level(level);
        for id in ["thornblade", "barkhide", "emberlore"] {
            c.skills.xp.insert(id.into(), xp);
        }
        assert_eq!(c.combat_level(), level);
    }

    #[test]
    fn equip_swaps_and_respects_combat_level() {
        let mut c = Character::new("Ada");
        let before = c.stats();
        c.add_item(Item::new(204, 1)).unwrap(); // Riveted Helm, level 4
        let idx = c.bag.find(204).unwrap();
        assert_eq!(
            c.equip(idx),
            Err(EquipError::Requires("Combat level".into(), 4))
        );
        combat_at(&mut c, 6);
        assert_eq!(c.equip(idx), Ok(EquipSlot::Head));
        assert!(c.stats().get(Stat::Defence) > before.get(Stat::Defence));
        assert_eq!(
            c.effective_appearance().get(Slot::Headgear).map(|p| p.id),
            Some(3)
        );
        // Swap: equip another weapon, old one lands in the same bag slot.
        c.add_item(Item::new(105, 1)).unwrap();
        let w = c.bag.find(105).unwrap();
        c.equip(w).unwrap();
        assert_eq!(c.bag.get(w).unwrap().def, 101);
        assert!(c.unequip(EquipSlot::Head).is_ok());
        assert!(!c.equipment.contains_key(&EquipSlot::Head));
        assert_eq!(
            c.equip(c.bag.find(RED_TONIC).unwrap()),
            Err(EquipError::NotEquippable)
        );
    }

    #[test]
    fn skills_level_and_trees_take_effect() {
        let mut c = Character::new("Ada");
        assert_eq!(
            (c.combat_level(), c.total_level()),
            (1, skills().min_total())
        );
        assert!(c.add_skill_xp("barkhide", 5).is_none());
        let up = c
            .add_skill_xp("barkhide", skills().xp_for_level(6))
            .unwrap();
        assert_eq!(up.to, 6);
        let hp = c.stats().get(Stat::MaxHp);
        c.buy_node("barkhide", "thick_skin").unwrap();
        assert_eq!(c.stats().get(Stat::MaxHp), hp + 6);
        assert_eq!(c.respec("barkhide"), 1);
        assert_eq!(c.stats().get(Stat::MaxHp), hp);
        // Weapon trees follow the wielded class (the starter blade).
        c.add_skill_xp("thornblade", skills().xp_for_level(12));
        let combo = c.combat().weapon.combo;
        for n in ["thornblade_grip", "thornblade_edge", "thornblade_combo"] {
            c.buy_node("thornblade", n).unwrap();
        }
        assert_eq!(c.combat().weapon.combo, combo + 1);
        // Tree abilities go on the bar; a respec takes them away again.
        c.add_skill_xp("emberlore", skills().xp_for_level(5));
        c.buy_node("emberlore", "cinder_bolt").unwrap();
        assert!(c.kit.knows("cinder_bolt"));
        assert_eq!(c.kit.bar[0].as_deref(), Some("cinder_bolt"));
        c.respec("emberlore");
        assert!(!c.kit.knows("cinder_bolt"));
        assert!(c.kit.bar[0].is_none());
        // Movement unlocks.
        assert!(!c.has_wall_jump());
        c.add_skill_xp("vaulting", skills().xp_for_level(2));
        c.buy_node("vaulting", "mossgrip").unwrap();
        assert!(c.has_wall_jump() && !c.has_double_jump());
        // XP bonus nodes boost their own skill.
        c.add_skill_xp("wayfaring", skills().xp_for_level(45));
        c.skills.auto_spend("wayfaring");
        let before = c.skills.xp("wayfaring");
        c.add_skill_xp("wayfaring", 100);
        assert!(c.skills.xp("wayfaring") - before > 100);
        let back = Character::from_json(&c.to_json()).unwrap();
        assert_eq!(back, c);
    }

    #[test]
    fn potions_and_death() {
        let mut c = Character::new("Ada");
        c.add_item(Item::new(HEARTY_DRAUGHT, 1)).unwrap();
        c.add_item(Item::new(EMBER_ELIXIR, 1)).unwrap();
        let q = c.quick_potion_slot().unwrap();
        assert_eq!(c.bag.get(q).unwrap().def, RED_TONIC, "smallest heal first");
        assert_eq!(c.use_item(q), Some(PotionEffect::Heal(35)));
        assert_eq!(c.healing_potions(), 3);
        let e = c.bag.find(EMBER_ELIXIR).unwrap();
        assert!(matches!(c.use_item(e), Some(PotionEffect::Fury { .. })));
        assert!(c.use_item(0).is_none() || c.bag.get(0).is_some());
        c.coins = 95;
        assert_eq!(c.apply_death_penalty(), 10);
        assert_eq!(c.coins, 85);
        c.coins = 0;
        assert_eq!(c.apply_death_penalty(), 0);
    }

    #[test]
    fn wardrobe_overrides_gear() {
        let mut c = Character::new("Ada");
        assert!(
            !c.set_look(Slot::Headgear, Some(Look::Part(8))),
            "not owned"
        );
        c.add_item(Item::new(203, 1)).unwrap();
        assert!(c.set_look(Slot::Headgear, Some(Look::Part(8))));
        assert_eq!(c.effective_appearance().get(Slot::Headgear).unwrap().id, 8);
        // Hide the weapon even though one is equipped.
        assert!(c.set_look(Slot::Weapon, Some(Look::Hidden)));
        assert!(c.effective_appearance().get(Slot::Weapon).is_none());
        assert!(c.set_look(Slot::Weapon, None));
        assert!(c.effective_appearance().get(Slot::Weapon).is_some());
        // Hair is not a wardrobe slot (changed directly on the base look).
        assert!(!c.set_look(Slot::Hair, Some(Look::Part(2))));
        let tint = Rgba8::rgb(1, 2, 3);
        c.set_tint(Slot::Cape, tint);
        assert_eq!(c.tint(Slot::Cape), tint);
        c.add_item(Item::new(501, 1)).unwrap();
        c.set_look(Slot::Cape, Some(Look::Part(2)));
        assert_eq!(c.effective_appearance().get(Slot::Cape).unwrap().tint, tint);
        // Gear looks: owned ones plus the catalogue's free looks; no locked ones.
        let opts = c.look_options(Slot::Headgear, 3);
        assert!(opts.contains(&8) && !opts.contains(&2));
        let free = crate::logic::cosmetic_catalog::catalog()
            .slot_items(Slot::Headgear)
            .filter(|i| i.source.kind == crate::logic::cosmetic_catalog::SourceKind::Free)
            .count();
        assert_eq!(opts.len(), 1 + free);
        assert!(c.look_options(Slot::Hair, 4).len() >= 30);
        // Weapon looks stay within the wielded class.
        c.owned_looks.insert((Slot::Weapon, 9));
        c.owned_looks.insert((Slot::Weapon, 10));
        let w = c.look_options(Slot::Weapon, 8);
        let class = c.wielded().unwrap();
        assert!(
            w.iter().all(|v| {
                crate::logic::cosmetic_catalog::weapon_variant_class(*v) == Some(class)
            })
        );
    }

    /// Reported by a player: a look picked for the first blade hid the training bow.
    #[test]
    fn a_look_for_one_kind_of_weapon_never_covers_another() {
        let mut c = Character::new("Ada");
        assert!(c.set_look(Slot::Weapon, Some(Look::Part(1))));
        let blade = c.equipment[&EquipSlot::Weapon].clone();
        for d in crate::logic::gift::rack() {
            c.equipment.insert(EquipSlot::Weapon, Item::new(d.id, 1));
            let shown = c.effective_appearance().get(Slot::Weapon).unwrap().id;
            assert_eq!(Some((Slot::Weapon, shown)), d.visual, "{}", d.name);
            assert_eq!(c.look_on(Slot::Weapon), None);
        }
        // Hidden stays hidden, whatever the kind.
        c.set_look(Slot::Weapon, Some(Look::Hidden));
        assert!(c.effective_appearance().get(Slot::Weapon).is_none());
        // Back to a blade: its look is still picked.
        c.set_look(Slot::Weapon, Some(Look::Part(1)));
        c.equipment.insert(EquipSlot::Weapon, blade);
        assert_eq!(c.look_on(Slot::Weapon), Some(Look::Part(1)));
        assert_eq!(c.effective_appearance().get(Slot::Weapon).unwrap().id, 1);
    }

    /// A hat picked in the creator lay over every helmet found later, and nothing said so.
    #[test]
    fn gear_under_a_look_says_why_it_is_not_seen() {
        let mut c = Character::new("Ada");
        c.add_item(Item::new(201, 1)).unwrap();
        let at = c.bag.iter().find(|(_, it)| it.def == 201).unwrap().0;
        assert_eq!(c.equip(at), Ok(EquipSlot::Head));
        assert_eq!(c.covered(EquipSlot::Head), None);
        assert!(c.set_look(Slot::Headgear, Some(Look::Part(13))));
        assert!(c.covered(EquipSlot::Head).unwrap().contains("Bandana"));
        c.set_look(Slot::Headgear, Some(Look::Hidden));
        assert!(c.covered(EquipSlot::Head).unwrap().contains("hides"));
        // The helmet's own look is the helmet; a trinket is never seen.
        let own = c.equipment[&EquipSlot::Head]
            .def()
            .unwrap()
            .visual
            .unwrap()
            .1;
        assert!(c.set_look(Slot::Headgear, Some(Look::Part(own))));
        assert_eq!(c.covered(EquipSlot::Head), None);
        assert_eq!(c.covered(EquipSlot::Trinket), None);
    }

    /// "Dropped 100 coins where you fell" was true only until one left the zone.
    #[test]
    fn coins_lost_at_a_death_wait_to_be_fetched() {
        let mut c = Character::new("Ada");
        c.coins = 1000;
        let lost = c.apply_death_penalty();
        c.coins_fell("mossgate_walk", V2::new(40.0, 336.0), lost);
        // Also over a saved game; older saves have none.
        let mut c = Character::from_json(&c.to_json()).unwrap();
        assert_eq!((c.coins, c.fallen.len()), (900, 1));
        c.fetch_fallen("hub", lost);
        assert_eq!(c.coins, 900, "they lie elsewhere");
        c.fetch_fallen("mossgate_walk", lost);
        c.fetch_fallen("mossgate_walk", lost);
        assert_eq!((c.coins, c.fallen.len()), (1000, 0), "once");
        for n in 0..50 {
            c.coins_fell("rootwound", V2::ZERO, n);
        }
        assert_eq!(c.fallen.len(), FALLEN_KEPT);
        assert_eq!(c.fallen.last().unwrap().coins, 49);
    }

    #[test]
    fn save_roundtrip_on_disk() {
        let mut c = Character::new("Ada");
        let mut it = Item::new(207, 1);
        it.rarity = Rarity::Epic;
        it.affixes.push(crate::logic::items::Affix {
            stat: Stat::Crit,
            value: 5,
        });
        c.add_item(it).unwrap();
        c.add_skill_xp("stride", 77);
        c.coins = 42;
        c.set_look(Slot::Weapon, Some(Look::Hidden));
        let dir = std::env::temp_dir().join(format!("coop-save-test-{}", std::process::id()));
        let path = dir.join("character.json");
        c.save_to(&path).unwrap();
        let back = Character::load_from(&path).unwrap();
        assert_eq!(back, c);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn hints_are_a_defaulted_field() {
        let mut c = Character::new("Ada");
        c.hints.mark("waypoint");
        let back = Character::from_json(&c.to_json()).unwrap();
        assert!(back.hints.seen("waypoint"));
        // A save from before the field: loads with no hint seen, the rest intact.
        let json = Character::new("Old").to_json();
        let mut v: serde_json::Value = serde_json::from_str(&json).unwrap();
        v["character"].as_object_mut().unwrap().remove("hints");
        let old = Character::from_json(&v.to_string()).unwrap();
        assert!(old.hints.seen.is_empty());
        assert_eq!(old.name, "Old");
    }

    #[test]
    fn rejects_future_saves() {
        let json = Character::new("x")
            .to_json()
            .replace("\"version\": 5", "\"version\": 999");
        assert!(matches!(
            Character::from_json(&json),
            Err(SaveError::TooNew(999))
        ));
    }

    #[test]
    fn migrates_v1_saves() {
        let v1 = r#"{
          "version": 1,
          "character": {
            "name": "Old Timer",
            "appearance": {"skin": {"r":1,"g":2,"b":3,"a":255},
              "parts": [["Body", {"id":1,"tint":{"r":255,"g":255,"b":255,"a":255}}]]},
            "level": 4, "xp": 12,
            "inventory": [{"def": 4, "rarity": "Legendary", "level": 3}, {"def": 99, "rarity": "Common", "level": 1}],
            "equipment": {"Weapon": {"def": 2, "rarity": "Rare", "level": 2}}
          }
        }"#;
        let c = Character::from_json(v1).unwrap();
        assert_eq!(c.name, "Old Timer");
        assert_eq!(c.combat_level(), 4);
        // The long blade's skill carries the level; wall jump came with level 4.
        assert_eq!(c.skill_level("longedge"), 4);
        assert!(c.has_wall_jump() && c.kit.moves.wall_jump);
        assert_eq!(c.equipment[&EquipSlot::Weapon].def, 102);
        assert_eq!(c.equipment[&EquipSlot::Weapon].rarity, Rarity::Rare);
        let helm = c.bag.find(204).expect("helm migrated");
        assert_eq!(c.bag.get(helm).unwrap().rarity, Rarity::Epic);
        assert!(c.appearance.get(Slot::Face).is_some(), "sanitised");
        assert!(c.owns_look(Slot::Headgear, 3));
    }

    #[test]
    fn migrates_v2_saves() {
        // A save written by the pre-economy game (version 2).
        let v2 = r#"{"version": 2, "character": {"name": "Veteran", "level": 7, "xp": 5,
            "coins": 321, "bag": [{"def": 951, "count": 4}, null, {"def": 102, "rarity": "Rare",
            "ilvl": 6, "affixes": [{"stat": "Crit", "value": 3}]}],
            "equipment": {"Weapon": {"def": 101}}, "owned_looks": [["Headgear", 2]]}}"#;
        let c = Character::from_json(v2).unwrap();
        assert_eq!(
            (c.name.as_str(), c.combat_level(), c.coins),
            ("Veteran", 7, 321)
        );
        assert_eq!(c.bag.count_of(951), 4);
        assert_eq!(c.bag.get(2).unwrap().upgrades, 0);
        assert!(c.econ.title.is_none() && c.econ.bounties.is_empty());
        assert!(c.owns_look(Slot::Headgear, 2));
        // Saving writes the current version, which loads back identically.
        let json = c.to_json();
        assert!(json.contains("\"version\": 5"));
        assert!(!json.contains("\"attributes\""));
        assert_eq!(Character::from_json(&json).unwrap(), c);
    }

    #[test]
    fn tolerant_of_missing_and_unknown_fields() {
        let json = r#"{"version":2,"character":{"name":"Min","future_field":true,
            "equipment":{"Head":{"def":101}}, "bag":[{"def":951,"count":5}]}}"#;
        let c = Character::from_json(json).unwrap();
        assert_eq!(c.name, "Min");
        assert!(c.equipment.is_empty(), "weapon in head slot dropped");
        assert_eq!(c.bag.count_of(951), 5);
        assert_eq!(c.combat_level(), 1);
    }

    #[test]
    fn boss_defeats_persist_and_old_saves_have_none() {
        let mut c = Character::new("Vel");
        assert!(c.record_boss_defeat("colossus"));
        assert!(!c.record_boss_defeat("colossus"), "first kill only once");
        let back = Character::from_json(&c.to_json()).unwrap();
        assert!(back.bosses_defeated.contains("colossus"));
        let old = r#"{"version":3,"character":{"name":"Old"}}"#;
        assert!(
            Character::from_json(old)
                .unwrap()
                .bosses_defeated
                .is_empty()
        );
    }

    #[test]
    fn v3_saves_load_with_an_empty_kit_and_level_unlocks() {
        let v3 = r#"{"version":3,"character":{"name":"Old","level":7,
            "bag":[{"def":951,"count":2}]}}"#;
        let c = Character::from_json(v3).unwrap();
        assert!(c.kit.relics.is_empty());
        // Abilities the old level 7 gave come from the migrated Emberlore tree and fill the bar.
        assert!(c.kit.knows("cinder_bolt") && c.kit.knows("rootquake"));
        assert!(c.kit.bar.iter().all(Option::is_some));
        assert!(c.has_wall_jump());
        let back = Character::from_json(&c.to_json()).unwrap();
        assert_eq!(back, c);
    }

    #[test]
    fn migrates_v4_saves_fairly() {
        // A v4 save: level 22, Might/Vigor/Agility spent, a hammer, abilities and relics.
        let v4 = r#"{"version":4,"character":{"name":"Vet","level":22,"xp":3000,
            "attributes":{"might":30,"vigor":24,"agility":9},"points":0,"coins":50,
            "equipment":{"Weapon":{"def":103,"ilvl":20}},
            "kit":{"learned":["cinder_bolt","moonhook"],"bar":["moonhook",null,null],
                   "relics":[{"def":701}]}}}"#;
        let c = Character::from_json(v4).unwrap();
        assert_eq!(Character::save_version_of(v4), Some(4));
        assert!(c.combat_level() >= 22, "combat {}", c.combat_level());
        assert_eq!(c.skill_level("stonebreak"), 27, "level + might / 6");
        assert_eq!(c.skill_level("barkhide"), 26);
        // Unlocks earned by level stay; learned abilities and the bar stay.
        assert!(c.kit.moves.wall_jump && c.kit.moves.double_jump);
        assert!(c.kit.learned.contains("moonhook"));
        assert_eq!(c.kit.bar[0].as_deref(), Some("moonhook"));
        assert_eq!(c.kit.relics.len(), 1);
        assert!(c.relic_slots() >= 4, "old level 22 had 4 relic slots");
        // Trees are spent: at least as strong as a fresh character of the same combat level
        // that spent its points the same way, and much stronger than a level-1 one.
        let fresh = Character::new("New");
        assert!(c.stats().get(Stat::MaxHp) > fresh.stats().get(Stat::MaxHp) + 60);
        assert!(c.combat().hit_damage(false) > fresh.combat().hit_damage(false));
        assert!(c.skills.unspent_total() <= 18 * 3);
        // Loads back identically as v5.
        let back = Character::from_json(&c.to_json()).unwrap();
        assert_eq!(back, c);
        assert_eq!(Character::save_version_of(&c.to_json()), Some(SAVE_VERSION));
    }

    /// A v5 save from before the professions (18 skills, no `prof`) keeps everything: the new
    /// skills start at level 1, relic slots and Total-level milestones are unchanged, the
    /// professions state starts empty, and it saves back with the new fields.
    #[test]
    fn pre_professions_v5_saves_keep_their_entitlements() {
        let sk = skills();
        let mut old = Character::new("Old");
        for (id, lvl) in [
            ("thornblade", 30),
            ("barkhide", 25),
            ("stride", 20),
            ("anvilwork", 14),
        ] {
            old.skills.xp.insert(id.into(), sk.xp_for_level(lvl));
        }
        old.coins = 321;
        let mut json: serde_json::Value = serde_json::from_str(&old.to_json()).unwrap();
        json["character"].as_object_mut().unwrap().remove("prof");
        let text = json.to_string();
        assert!(!text.contains("\"prof\""));
        let c = Character::from_json(&text).unwrap();
        for p in [
            "delving",
            "foraging",
            "angling",
            "scrounging",
            "hearthcraft",
            "stillwork",
        ] {
            assert_eq!(c.skill_level(p), 1, "{p}");
        }
        assert_eq!(c.coins, 321);
        assert_eq!(c.combat_level(), old.combat_level());
        // The old Total (18 skills) against the authored thresholds = the new Total (24)
        // against the shifted ones.
        let old_total = c.total_level() - (sk.min_total() - sk.total_baseline);
        let authored = sk
            .relic_slots_by_total
            .iter()
            .filter(|(t, _)| *t <= old_total)
            .map(|(_, n)| usize::from(*n))
            .max()
            .unwrap_or(1);
        assert_eq!(c.relic_slots(), authored);
        for m in crate::logic::compendium::MILESTONES
            .iter()
            .filter(|m| m.metric == crate::logic::compendium::Metric::TotalLevel)
        {
            assert_eq!(
                c.total_level() >= m.target(),
                old_total >= m.need,
                "{}",
                m.id
            );
        }
        assert_eq!(c.prof, crate::logic::prof::ProfSave::default());
        // The moved brews stay open to the old smith (Anvilwork 14 = Wrath Tincture).
        let acct = crate::logic::account::Account::default();
        let wrath = crate::logic::crafting::recipe("wrath_tincture").unwrap();
        assert!(crate::logic::crafting::skill_ok(&c, wrath));
        assert!(!matches!(
            crate::logic::crafting::can_craft(&c, &acct, wrath),
            Err(crate::logic::crafting::ForgeError::NeedsSkill(..))
        ));
        let back = Character::from_json(&c.to_json()).unwrap();
        assert_eq!(back, c);
        assert!(c.to_json().contains("\"prof\""));
    }

    #[test]
    fn relics_wear_feed_stats_and_round_trip() {
        use crate::logic::kit::{RELIC_ITEM_BASE, kit};
        let mut c = Character::new("R");
        let rampart = kit().relic_by_id("rampart_stone").unwrap().num;
        let wick = kit().relic_by_id("ember_wick").unwrap().num;
        c.bag.add(Item::new(RELIC_ITEM_BASE + rampart, 1)).unwrap();
        c.bag.add(Item::new(RELIC_ITEM_BASE + wick, 1)).unwrap();
        let def_before = c.stats().get(crate::logic::stats::Stat::Defence);
        let i = c.bag.find(RELIC_ITEM_BASE + rampart).unwrap();
        c.wear_relic(i).unwrap();
        assert_eq!(
            c.stats().get(crate::logic::stats::Stat::Defence),
            def_before + 6
        );
        // One slot at level 1.
        let j = c.bag.find(RELIC_ITEM_BASE + wick).unwrap();
        assert_eq!(c.wear_relic(j), Err(RelicError::NoFreeSlot));
        // Not a relic.
        let k = c.bag.find(RED_TONIC).unwrap();
        assert_eq!(c.wear_relic(k), Err(RelicError::NotARelic));
        let back = Character::from_json(&c.to_json()).unwrap();
        assert_eq!(back.kit.relics.len(), 1);
        c.remove_relic(0).unwrap();
        assert!(c.kit.relics.is_empty());
        assert!(c.bag.find(RELIC_ITEM_BASE + rampart).is_some());
    }

    #[test]
    fn lorestones_and_unlock_items_teach_once() {
        use crate::logic::items::{MOSSGRIP_CLAWS, UPDRAFT_PLUME};
        use crate::logic::kit::{LORESTONE_ITEM_BASE, kit};
        let mut c = Character::new("L");
        let hook = kit().ability("moonhook").unwrap().num;
        c.bag
            .add(Item::new(LORESTONE_ITEM_BASE + u16::from(hook), 2))
            .unwrap();
        let i = c.bag.find(LORESTONE_ITEM_BASE + u16::from(hook)).unwrap();
        assert_eq!(c.use_kit_item(i), Some(KitUse::Learned("Moonhook".into())));
        assert!(c.kit.learned.contains("moonhook"));
        assert_eq!(c.kit.bar[0].as_deref(), Some("moonhook"));
        let i = c.bag.find(LORESTONE_ITEM_BASE + u16::from(hook)).unwrap();
        assert_eq!(
            c.use_kit_item(i),
            Some(KitUse::AlreadyKnown("Moonhook".into()))
        );
        assert_eq!(c.bag.count_of(LORESTONE_ITEM_BASE + u16::from(hook)), 1);
        c.bag.add(Item::new(MOSSGRIP_CLAWS, 1)).unwrap();
        c.bag.add(Item::new(UPDRAFT_PLUME, 1)).unwrap();
        let i = c.bag.find(UPDRAFT_PLUME).unwrap();
        assert_eq!(
            c.use_kit_item(i),
            Some(KitUse::Unlocked(MoveUnlock::DoubleJump))
        );
        assert!(c.has_double_jump());
        let i = c.bag.find(MOSSGRIP_CLAWS).unwrap();
        c.use_kit_item(i);
        assert!(c.has_wall_jump());
        let back = Character::from_json(&c.to_json()).unwrap();
        assert!(back.kit.moves.double_jump && back.kit.moves.wall_jump);
        assert!(c.use_kit_item(c.bag.find(RED_TONIC).unwrap()).is_none());
    }

    #[test]
    fn sounding_records_are_a_defaulted_save_field() {
        use crate::logic::sounding::{RoomId, SoundingSave};
        // Old saves (no `sounding` field) load with empty records; a saved record survives.
        let mut c = Character::new("Old");
        let mut s = SoundingSave::default();
        assert!(s.cleared(&RoomId::first(10, 1)));
        c.sounding = s.clone();
        let mut v: serde_json::Value = serde_json::from_str(&c.to_json()).unwrap();
        assert_eq!(Character::from_json(&v.to_string()).unwrap().sounding, s);
        v["character"].as_object_mut().unwrap().remove("sounding");
        let old = Character::from_json(&v.to_string()).unwrap();
        assert_eq!(old.sounding, SoundingSave::default());
        assert_eq!(old.name, "Old");
    }

    #[test]
    fn trial_records_are_a_defaulted_save_field() {
        use crate::logic::trials::{Outcome, RunId, TrialKind, TrialSave};
        let mut c = Character::new("Old");
        let run = RunId::new(TrialKind::Linked, 1, 9, 0);
        let o = Outcome {
            kind: TrialKind::Linked,
            secs: 321.0,
            falls: 1,
            bonus: 70,
            party: 3,
        };
        c.trials.record(&run, &o, 5, 9).unwrap();
        let mut v: serde_json::Value = serde_json::from_str(&c.to_json()).unwrap();
        let back = Character::from_json(&v.to_string()).unwrap();
        assert_eq!(back.trials, c.trials);
        assert!(back.trials.seals > 0);
        // A save from before trials (no `trials` field) loads with empty records.
        v["character"].as_object_mut().unwrap().remove("trials");
        let old = Character::from_json(&v.to_string()).unwrap();
        assert_eq!(old.trials, TrialSave::default());
        assert_eq!(old.name, "Old");
        // Unknown fields inside it (a newer game) are ignored.
        let mut v2: serde_json::Value = serde_json::from_str(&c.to_json()).unwrap();
        v2["character"]["trials"]["future"] = serde_json::json!(1);
        assert_eq!(
            Character::from_json(&v2.to_string()).unwrap().trials,
            c.trials
        );
    }
}
