//! What a foe leaves behind, worked out from the tables that the kills are rolled from
//! (`balance.json`, `cosmetics.json`, `logic/{minis,named,giant}.rs`): nothing is listed here by hand.

use super::{Entry, FATHOM, Region};
use crate::logic::balance::balance;
use crate::logic::cosmetic_catalog::{self as looks, SourceKind};
use crate::logic::enemy_ai::EnemyDef;
use crate::logic::items::{DefId, item_def};
use crate::logic::kit::drops::PLUME_BOSS_PCT;
use crate::logic::kit::kit;
use crate::logic::lodging::catalog::{self as rooms, Source as RoomSource};
use crate::logic::named::source;
use crate::logic::{giant, items, minis};

/// When something is to be had.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum When {
    /// Any win, with this chance (percent).
    Any(f32),
    /// Once: the first win of a character (`true`: of the account).
    First(bool),
    /// By the rules of named gear (docs/NAMED_GEAR.md).
    Named,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Spoil {
    pub what: String,
    /// The item, if it is one.
    pub def: Option<DefId>,
    pub when: When,
}

/// In words, for whoever hasn't counted yet.
pub fn odds_word(pct: f32) -> &'static str {
    match pct {
        p if p >= 99.5 => "every time",
        p if p >= 50.0 => "mostly",
        p if p >= 20.0 => "often",
        p if p >= 7.0 => "now and then",
        _ => "seldom",
    }
}

fn item(def: DefId, when: When) -> Option<Spoil> {
    Some(Spoil {
        what: item_def(def)?.name.to_owned(),
        def: Some(def),
        when,
    })
}

fn say(what: String, when: When) -> Spoil {
    Spoil {
        what,
        def: None,
        when,
    }
}

/// How often a win rolls on the kind's own table: heavy ones and bosses several times. (A mini-boss
/// beaten again has its own on it once, `minis::repeat_loot`; a rare foe pays like an elite: twice.)
fn rolls(def: &EnemyDef) -> i32 {
    if def.is_mini() {
        1
    } else if def.is_rare() {
        2
    } else {
        def.loot_rolls.max(1) as i32
    }
}

/// Everything that foe leaves and others don't, the likeliest first.
pub fn of(e: &Entry) -> Vec<Spoil> {
    if e.key == FATHOM {
        let gift = |g: giant::Gift| say(g.describe(), When::First(false));
        return giant::Gift::ALL.into_iter().map(gift).collect();
    }
    let Some(def) = e.def() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if let Some(r) = minis::reward_of(&def.key) {
        let id = match r {
            minis::Reward::Gear(id) => Some(id),
            minis::Reward::Relic(id) => kit()
                .relic_by_id(id)
                .map(|r| crate::logic::kit::data::RELIC_ITEM_BASE + r.num),
            minis::Reward::Title(_) => None,
        };
        let once = matches!(r, minis::Reward::Title(_));
        let mut s = say(r.describe(), When::First(once));
        s.def = id;
        out.push(s);
    }
    if let Some(f) = minis::find_of(&def.key) {
        out.push(say(f.describe(), When::First(true)));
    }
    if def.is_boss() {
        out.push(say("An epic piece of gear".to_owned(), When::First(false)));
    }
    let boss = |s: &looks::Source| {
        s.kind == SourceKind::Boss && s.boss.as_deref() == Some(def.key.as_str())
    };
    let cat = looks::catalog();
    for i in cat.items.iter().filter(|i| boss(&i.source)) {
        out.push(say(format!("Look: {}", i.name), When::First(true)));
    }
    for (kind, word) in [
        (looks::Extra::Companion, "Companion"),
        (looks::Extra::Pattern, "Pattern"),
        (looks::Extra::Badge, "Badge"),
        (looks::Extra::Plate, "Plate"),
        (looks::Extra::Stance, "Stance"),
    ] {
        for x in cat.extras(kind) {
            if boss(&x.source) {
                out.push(say(format!("{word}: {}", x.name), When::First(true)));
            }
            if x.source.kind == SourceKind::Drop && x.source.foes.contains(&def.id) {
                let pct = x.source.per_mille.unwrap_or(10) as f32 / 10.0;
                // (Only where it lives itself.)
                let land = Region::ALL
                    .into_iter()
                    .find(|r| x.source.biome.as_deref() == Some(r.biome()));
                let at = land.map_or(String::new(), |r| format!(", in the {}", r.name()));
                out.push(say(format!("{word}: {}{at}", x.name), When::Any(pct)));
            }
        }
    }
    for f in &rooms::catalog().furnishings {
        if matches!(&f.source, RoomSource::Boss { boss } if *boss == def.key) {
            let what = format!("For your lodging: {}", f.name);
            out.push(say(what, When::First(false)));
        }
    }
    if let Some(src) = source::of_foe(&def.key) {
        out.extend(src.pieces().filter_map(|id| item(id, When::Named)));
    }
    if def.is_boss() {
        out.push(say("A Lorestone".to_owned(), When::Any(100.0)));
        let pct = kit().relic_drop.boss as f32;
        out.push(say("A relic".to_owned(), When::Any(pct)));
        out.extend(item(items::UPDRAFT_PLUME, When::Any(PLUME_BOSS_PCT as f32)));
    }
    // (Whoever pays nothing by themselves has no rolls: what comes out of Old Fathom's beard.)
    if let Some(t) = balance()
        .loot
        .kinds
        .get(&def.key)
        .filter(|_| def.loot_rolls > 0)
    {
        let total = t.table.iter().map(|(_, w)| *w).sum::<u32>().max(1) as f32;
        let mut own: Vec<Spoil> = t
            .table
            .iter()
            .filter_map(|(id, w)| {
                let once = t.chance_pct as f32 / 100.0 * *w as f32 / total;
                let pct = 100.0 * (1.0 - (1.0 - once).powi(rolls(def)));
                item(*id, When::Any(pct))
            })
            .collect();
        let pct = |s: &Spoil| match s.when {
            When::Any(p) => p,
            _ => 0.0,
        };
        own.sort_by(|a, b| pct(b).total_cmp(&pct(a)));
        out.extend(own);
    }
    out
}

/// What everybody of its region may have on them besides: the biome's own table.
pub fn around(e: &Entry) -> Vec<DefId> {
    let t = balance().loot.biomes.get(e.region.biome());
    let all = t.iter().flat_map(|t| &t.table);
    all.map(|(d, _)| *d).collect()
}
