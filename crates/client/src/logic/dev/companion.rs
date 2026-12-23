//! The `companion` command and `--companion=`: what was asked for, checked against the catalogue
//! and the bond levels, and applied to the account. What the running game does with it:
//! `nodes/game/dev/companion.rs`.

use super::names::{Found, Named, Names, find};
use crate::logic::account::Account;
use crate::logic::companion::bond::{self, LEVELS, MAX_LEVEL};
use crate::logic::cosmetic_catalog::{CosExtra, catalog};

/// The command's first words.
pub const ACTIONS: &[&str] = &[
    "grant", "out", "bond", "colour", "wear", "name", "pet", "call", "where",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// Everyone, or one (its number).
    Grant(Option<u8>),
    /// This one comes along (0: whoever is out goes home).
    Out(u8),
    /// The bond level of whoever is out.
    Bond(u8),
    /// Colours and accessories depend on who is out: [`colour`], [`wears`].
    Colour(String),
    Wear(String),
    /// Empty: it goes by its species again.
    Name(String),
    Pet,
    Call,
    Where,
}

fn companions() -> Vec<Named> {
    catalog()
        .companions
        .iter()
        .map(|e| Named::new(&e.id, &e.name))
        .collect()
}

fn accessories() -> Vec<Named> {
    catalog()
        .accessories
        .iter()
        .map(|a| Named::new(&a.id, &a.name))
        .collect()
}

/// What may follow each action (completion).
pub fn fill(n: &mut Names) {
    let with = |word: &str, about: &str, mut l: Vec<Named>| {
        l.insert(0, Named::new(word, about));
        l
    };
    n.set_companion_words("grant", with("all", "Everyone", companions()));
    n.set_companion_words("out", with("none", "Sent home", companions()));
    n.set_companion_words("wear", with("none", "Nothing", accessories()));
    let count = catalog()
        .companions
        .iter()
        .map(|e| e.colours.len())
        .max()
        .unwrap_or(0);
    let colours = (0..count).map(|i| {
        let l = bond::colour_level(i as u8);
        Named::new(i.to_string(), format!("bond {l}"))
    });
    n.set_companion_words("colour", colours.collect());
    let levels = (1..=MAX_LEVEL).map(|l| Named::new(l.to_string(), ""));
    n.set_companion_words("bond", levels.collect());
}

fn pick(list: &[Named], typed: &str, noun: &str) -> Result<String, String> {
    match find(list, typed) {
        Found::One(id) => Ok(id),
        Found::Many(ids) => Err(format!("`{typed}` could be {}", ids.join(", "))),
        Found::None(near) if near.is_empty() => Err(format!("`{typed}` is not {noun}")),
        Found::None(near) => Err(format!(
            "`{typed}` is not {noun} (did you mean {}?)",
            near.join(" or ")
        )),
    }
}

fn species(typed: &str) -> Result<&'static CosExtra, String> {
    let id = pick(&companions(), typed, "a companion")?;
    catalog()
        .companions
        .iter()
        .find(|e| e.id == id)
        .ok_or_else(|| format!("`{typed}` is not a companion"))
}

/// Reads `companion <action> [what]`.
pub fn ask(action: &str, what: Option<&str>) -> Result<Ask, String> {
    let need = |expected: &str| what.ok_or_else(|| format!("{action} what? Expected {expected}"));
    let nothing = |a: Ask| match what {
        Some(w) => Err(format!("nothing more expected at `{w}`")),
        None => Ok(a),
    };
    let word = |w: &str| what.is_some_and(|x| x.eq_ignore_ascii_case(w));
    Ok(match action {
        "grant" if word("all") => Ask::Grant(None),
        "grant" => Ask::Grant(Some(species(need("a companion, or all")?)?.num)),
        "out" if word("none") => Ask::Out(0),
        "out" => Ask::Out(species(need("a companion, or none")?)?.num),
        "bond" => {
            let range = format!("a level from 1 to {MAX_LEVEL}");
            let w = need(&range)?;
            match w.parse::<u8>() {
                Ok(l) if (1..=MAX_LEVEL).contains(&l) => Ask::Bond(l),
                _ => return Err(format!("bond can't be `{w}`: expected {range}")),
            }
        }
        "colour" => Ask::Colour(need("a number (0 is the one it comes in) or a name")?.to_owned()),
        "wear" => Ask::Wear(need("an accessory, or none")?.to_owned()),
        "name" => Ask::Name(what.unwrap_or_default().to_owned()),
        "pet" => nothing(Ask::Pet)?,
        "call" => nothing(Ask::Call)?,
        "where" => nothing(Ask::Where)?,
        _ => return Err(format!("expected one of {}", ACTIONS.join(", "))),
    })
}

/// A colour of `e` by number or name, and the bond level that brings it.
pub fn colour(e: &CosExtra, typed: &str) -> Result<(u8, u8), String> {
    let names: Vec<Named> = e
        .colours
        .iter()
        .enumerate()
        .map(|(i, c)| Named::new(i.to_string(), &c.name))
        .collect();
    let i = match typed.parse::<usize>() {
        Ok(i) if i < names.len() => i,
        Ok(_) => {
            return Err(format!(
                "{} has colours 0 to {}",
                e.name,
                names.len().saturating_sub(1)
            ));
        }
        Err(_) => pick(&names, typed, "one of its colours")?
            .parse()
            .unwrap_or(0),
    };
    Ok((i as u8, bond::colour_level(i as u8)))
}

/// An accessory `e` may wear (0: none), and the bond level that brings it.
pub fn wears(e: &CosExtra, typed: &str) -> Result<(u8, u8), String> {
    if typed.eq_ignore_ascii_case("none") {
        return Ok((0, 1));
    }
    let id = pick(&accessories(), typed, "an accessory")?;
    if let Some(a) = catalog().accessory_by_id(&id).filter(|a| a.found) {
        return Ok((a.num, 1));
    }
    let (Some(at), Some(a)) = (
        e.wears.iter().position(|w| *w == id),
        catalog().accessory_by_id(&id),
    ) else {
        return Err(format!("{} only wears {}", e.name, e.wears.join(", ")));
    };
    Ok((a.num, bond::WEAR_LEVELS[at]))
}

/// The account has found accessory `num`, if it is one of those that are found.
pub fn find_wear(acct: &mut Account, num: u8) {
    if let Some(a) = catalog().accessory(num).filter(|a| a.found) {
        let key = crate::logic::cosmetic_catalog::key_wear(&a.id);
        acct.cosmetics.insert(key);
    }
}

/// The bond a companion has when it just reached `level`.
pub fn xp_of(level: u8) -> u32 {
    LEVELS[usize::from(level.clamp(1, MAX_LEVEL)) - 1]
}

/// `--companion=<id>[:name[:colour[:accessory[:bond]]]]`. Parts left empty stay as they are.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Launch {
    pub id: String,
    pub name: Option<String>,
    pub colour: Option<String>,
    pub wears: Option<String>,
    pub bond: Option<u8>,
}

impl Launch {
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split(':').map(str::trim);
        let id = parts.next().filter(|p| !p.is_empty())?.to_owned();
        let mut next = || {
            parts
                .next()
                .filter(|p| !p.is_empty())
                .map(ToOwned::to_owned)
        };
        Some(Self {
            id,
            name: next(),
            colour: next(),
            wears: next(),
            bond: next()
                .and_then(|b| b.parse().ok())
                .map(|b: u8| b.clamp(1, MAX_LEVEL)),
        })
    }

    /// The account has met it, and knows it as asked. A colour or accessory it isn't close enough
    /// for brings the bond it takes. Returns its number.
    pub fn apply(&self, acct: &mut Account) -> Result<u8, String> {
        let e = species(&self.id)?;
        let colour = self.colour.as_deref().map(|c| colour(e, c)).transpose()?;
        let wears = self.wears.as_deref().map(|w| wears(e, w)).transpose()?;
        bond::grant(acct, &e.id);
        find_wear(acct, wears.map_or(0, |(n, _)| n));
        let b = acct.companions.entry(e.id.clone()).or_default();
        if let Some(l) = self.bond {
            b.xp = xp_of(l);
        }
        if let Some(n) = &self.name {
            b.name.clone_from(n);
        }
        for level in [colour, wears].into_iter().flatten().map(|(_, l)| l) {
            b.xp = b.xp.max(xp_of(level));
        }
        if let Some((c, _)) = colour {
            b.colour = c;
        }
        if let Some((w, _)) = wears {
            b.wears = w;
        }
        bond::sanitize(acct);
        Ok(e.num)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wickling() -> &'static CosExtra {
        species("wickling").unwrap()
    }

    #[test]
    fn what_was_typed_is_understood() {
        let num = wickling().num;
        for (action, what, want) in [
            ("grant", Some("all"), Ask::Grant(None)),
            ("grant", Some("wickling"), Ask::Grant(Some(num))),
            ("grant", Some("Wickling"), Ask::Grant(Some(num))),
            ("out", Some("wick"), Ask::Out(num)),
            ("out", Some("none"), Ask::Out(0)),
            ("bond", Some("7"), Ask::Bond(7)),
            ("colour", Some("2"), Ask::Colour("2".into())),
            ("wear", Some("none"), Ask::Wear("none".into())),
            ("name", Some("Sir Pip"), Ask::Name("Sir Pip".into())),
            ("name", None, Ask::Name(String::new())),
            ("pet", None, Ask::Pet),
            ("call", None, Ask::Call),
            ("where", None, Ask::Where),
        ] {
            assert_eq!(ask(action, what), Ok(want), "{action} {what:?}");
        }
        for (action, what, why) in [
            ("grant", None, "a companion, or all"),
            ("grant", Some("wicklin_"), "did you mean wickling"),
            ("grant", Some("crab"), "could be potlid_crab, ferry_crab"),
            ("out", Some("dragon"), "not a companion"),
            ("bond", Some("0"), "from 1 to 10"),
            ("bond", Some("11"), "from 1 to 10"),
            ("bond", None, "from 1 to 10"),
            ("colour", None, "a number"),
            ("wear", None, "an accessory"),
            ("pet", Some("x"), "nothing more expected"),
            ("feed", None, "expected one of grant"),
        ] {
            let e = ask(action, what).unwrap_err();
            assert!(e.contains(why), "{action} {what:?}: {e}");
        }
    }

    #[test]
    fn looks_name_the_bond_they_take() {
        let e = wickling();
        assert_eq!(colour(e, "0"), Ok((0, 1)));
        assert_eq!(colour(e, "2"), Ok((2, bond::COLOUR_LEVELS[1])));
        assert_eq!(colour(e, "rosewax"), Ok((2, bond::COLOUR_LEVELS[1])));
        assert!(colour(e, "4").unwrap_err().contains("0 to 3"));
        assert!(colour(e, "plaid").is_err());
        assert_eq!(wears(e, "none"), Ok((0, 1)));
        let bow = catalog().accessory_by_id("bow").unwrap().num;
        assert_eq!(wears(e, "bow"), Ok((bow, bond::WEAR_LEVELS[0])));
        assert_eq!(wears(e, "Ribbon Bow"), Ok((bow, bond::WEAR_LEVELS[0])));
        assert!(wears(e, "crown").unwrap_err().contains("only wears"));
        for l in 1..=MAX_LEVEL {
            assert_eq!(bond::level_of(xp_of(l)), l);
        }
    }

    #[test]
    fn the_launch_flag_sets_an_account_up() {
        assert_eq!(Launch::parse(""), None);
        let bare = Launch::parse("wickling").unwrap();
        assert_eq!(
            (bare.id.as_str(), &bare.name, bare.bond),
            ("wickling", &None, None)
        );
        let mut acct = Account::default();
        assert_eq!(bare.apply(&mut acct), Ok(wickling().num));
        assert_eq!(bond::record(&acct, wickling().num).level(), 1);
        // A look it isn't close enough for brings the bond; parts may be left empty.
        let l = Launch::parse("wickling:Pip::bow").unwrap();
        assert_eq!((&l.colour, l.wears.as_deref()), (&None, Some("bow")));
        l.apply(&mut acct).unwrap();
        let b = bond::record(&acct, wickling().num);
        assert_eq!((b.name.as_str(), b.colour, b.level()), ("Pip", 0, 3));
        assert_ne!(b.wears, 0);
        let all = Launch::parse("wickling:Moss:2:bow:9").unwrap();
        all.apply(&mut acct).unwrap();
        let b = bond::record(&acct, wickling().num);
        assert_eq!((b.name.as_str(), b.colour, b.level()), ("Moss", 2, 9));
        // The rest stays when only the name is given.
        Launch::parse("wickling:Fern")
            .unwrap()
            .apply(&mut acct)
            .unwrap();
        let b = bond::record(&acct, wickling().num);
        assert_eq!((b.name.as_str(), b.colour, b.level()), ("Fern", 2, 9));
        assert!(Launch::parse("dragon").unwrap().apply(&mut acct).is_err());
        assert!(
            Launch::parse("wickling::9")
                .unwrap()
                .apply(&mut acct)
                .is_err()
        );
        assert_eq!(bond::met(&acct), 1);
    }
}
