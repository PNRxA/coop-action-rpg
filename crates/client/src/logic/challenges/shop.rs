//! What glints buy: looks and nothing else. Everything is always on sale and nothing ever leaves
//! the shop; one piece a week is a quarter off, every piece in turn.
//!
//! The list comes from the catalogues: dyes (`DyeSource::Challenge`), cosmetics (source kind
//! `challenge` with a `price`) and furnishings (`Source::Glints`). Titles have no price anywhere
//! else, so theirs are here. All of it is the account's, except furnishings, which go to the
//! room of the character who buys them.

use crate::logic::account::Account;
use crate::logic::character::Character;
use crate::logic::compendium::title_name;
use crate::logic::cosmetic_catalog::{self as cosmetics, Extra, SourceKind};
use crate::logic::cosmetics::{DYE_CATALOG, DyeSource};
use crate::logic::lodging::catalog::{Source, catalog as furnishings};

/// Titles for sale (ids of `compendium::TITLES`) and their price in glints.
pub const TITLES: &[(&str, u32)] = &[
    ("day_keeper", 60),
    ("wick_trimmer", 80),
    ("the_everlit", 200),
];

/// Percent off the piece of the week.
pub const DEAL_PCT: u32 = 25;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum What {
    Dye,
    Title,
    /// A paper-doll part.
    Look,
    /// A pattern, companion, badge, title style or stance.
    Extra(&'static str),
    Furnishing,
}

impl What {
    /// "dye", "badge", ... for the list.
    pub fn name(self) -> &'static str {
        match self {
            What::Dye => "dye",
            What::Title => "title",
            What::Look => "look",
            What::Extra("plate") => "title style",
            What::Extra(k) => k,
            What::Furnishing => "furnishing",
        }
    }
}

/// One thing for sale.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    /// `dye/<id>`, `title/<id>`, `furnishing/<key>`, or the cosmetic's unlock key.
    pub key: String,
    /// Its id in its own catalogue.
    pub id: String,
    pub what: What,
    pub name: String,
    /// Full price in glints.
    pub price: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuyError {
    Unknown,
    Owned,
    /// It costs this many glints.
    CantAfford(u32),
}

impl std::fmt::Display for BuyError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BuyError::Unknown => f.write_str("not for sale"),
            BuyError::Owned => f.write_str("you already have it"),
            BuyError::CantAfford(n) => write!(f, "it costs {n} glints"),
        }
    }
}

/// Everything for sale, in the list's order: by kind, cheapest first.
pub fn all() -> Vec<Piece> {
    let mut out = Vec::new();
    let mut add = |key: String, id: &str, what, name: &str, price| {
        out.push(Piece {
            key,
            id: id.to_owned(),
            what,
            name: name.to_owned(),
            price,
        });
    };
    for d in DYE_CATALOG {
        if let DyeSource::Challenge(price) = d.source {
            add(format!("dye/{}", d.id), d.id, What::Dye, d.name, price);
        }
    }
    for (id, price) in TITLES {
        let name = title_name(id).unwrap_or(id);
        add(format!("title/{id}"), id, What::Title, name, *price);
    }
    let cat = cosmetics::catalog();
    // (A piece without a price is a mistake in the data: not for sale rather than free.)
    let price = |s: &cosmetics::Source| s.price.filter(|_| s.kind == SourceKind::Challenge);
    for i in &cat.items {
        if let Some(p) = price(&i.source) {
            add(cosmetics::key_item(&i.id), &i.id, What::Look, &i.name, p);
        }
    }
    for kind in [
        Extra::Pattern,
        Extra::Companion,
        Extra::Badge,
        Extra::Plate,
        Extra::Stance,
    ] {
        for e in cat.extras(kind) {
            if let Some(p) = price(&e.source) {
                let key = cosmetics::key_extra(kind, &e.id);
                add(key, &e.id, What::Extra(kind.key()), &e.name, p);
            }
        }
    }
    for f in furnishings().all() {
        if f.source == Source::Glints {
            let key = format!("furnishing/{}", f.key);
            add(key, &f.key, What::Furnishing, &f.name, f.price);
        }
    }
    out.sort_by(|a, b| (a.what, a.price, &a.key).cmp(&(b.what, b.price, &b.key)));
    out
}

/// The key of the piece that is cheaper in `week`: every piece in turn, one a week.
pub fn deal(week: u32) -> Option<String> {
    let mut keys: Vec<String> = all().into_iter().map(|p| p.key).collect();
    // (By key, so neighbours in the list don't follow each other.)
    keys.sort_by_key(|k| super::pool::rank(true, 0, 0, k));
    let i = week as usize % keys.len().max(1);
    keys.into_iter().nth(i)
}

/// What a piece costs in `week`.
pub fn price(p: &Piece, week: u32) -> u32 {
    if deal(week).as_ref() == Some(&p.key) {
        p.price * (100 - DEAL_PCT) / 100
    } else {
        p.price
    }
}

/// Does the account (for a furnishing: this character) have it?
pub fn owned(a: &Account, c: &Character, p: &Piece) -> bool {
    match p.what {
        What::Dye => a.dyes.contains(&p.id),
        What::Title => a.titles.contains(&p.id),
        What::Look | What::Extra(_) => a.cosmetics.contains(&p.key),
        What::Furnishing => c.lodging.owned_count(furnishings(), &p.id) > 0,
    }
}

/// Buys a piece by its key at `week`'s price: glints down and the piece in, or nothing at all.
/// Returns what it cost. Save both files after it.
pub fn buy(a: &mut Account, c: &mut Character, key: &str, week: u32) -> Result<u32, BuyError> {
    let all = all();
    let p = all.iter().find(|p| p.key == key).ok_or(BuyError::Unknown)?;
    if owned(a, c, p) {
        return Err(BuyError::Owned);
    }
    let cost = price(p, week);
    let left = a.challenges.glints.checked_sub(cost);
    let left = left.ok_or(BuyError::CantAfford(cost))?;
    let got = match p.what {
        What::Dye => a.dyes.insert(p.id.clone()),
        What::Title => a.titles.insert(p.id.clone()),
        What::Look | What::Extra(_) => cosmetics::grant_key(a, &p.key),
        What::Furnishing => c.lodging.grant(furnishings(), &p.id),
    };
    if !got {
        return Err(BuyError::Owned);
    }
    a.challenges.glints = left;
    // (A look is this character's to wear at once.)
    a.sync_character(c);
    Ok(cost)
}
