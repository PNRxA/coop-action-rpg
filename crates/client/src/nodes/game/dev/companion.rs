//! The `companion` command (what it accepts: `logic/dev/companion.rs`).

use super::{Command, Out, say};
use crate::logic::companion::bond;
use crate::logic::cosmetic_catalog::{CosExtra, Extra, catalog, extra_unlocked};
use crate::logic::dev::companion::{self, ACTIONS, Ask};
use crate::logic::dev::menu::View;
use crate::logic::dev::registry::{opt, req};
use crate::logic::dev::{Args, Domain, Kind, Section, Spec};
use crate::nodes::game::{Game, Session};

pub(super) const COMMANDS: &[Command] = &[Command::game(
    Spec::new(
        "companion",
        Section::Character,
        "Meets companions, takes one out, changes its bond, name and look",
    )
    .args(&[
        req("action", Kind::Word(ACTIONS)),
        opt("what", Kind::TextLike(Domain::Companion)),
    ])
    .more("grant <companion|all>; out <companion|none>; bond <1-10>; colour <0-3 or its name>; wear <accessory|none>; name [text] (nothing: its species); pet; call; where: how far off yours is, what it does, and everyone else's as you see them. All but grant and out are about the one that is out. Companions are shared by every character of the account.")
    .examples(&[
        "companion grant wickling; companion out wickling",
        "companion bond 7; companion colour 2; companion wear bow",
        "companion name Pip",
    ]),
    run,
)];

pub(super) fn view(g: &Game, v: &mut View) {
    let acct = g.acct();
    v.companions = catalog()
        .companions
        .iter()
        .filter(|e| extra_unlocked(acct, Extra::Companion, e))
        .map(|e| (e.id.clone(), bond::record(acct, e.num).level()))
        .collect();
    let out = g.character.appearance.style.companion;
    v.companion_out = bond::owned(acct, out).map(|e| e.id.clone());
}

fn run(g: &mut Game, a: &Args) -> Out {
    let err = |e: String| format!("companion: {e}");
    let ask = companion::ask(a.need("action"), a.str("what")).map_err(err)?;
    let num = g.character.appearance.style.companion;
    let out = bond::owned(g.acct(), num)
        .ok_or_else(|| err("nobody is out (`companion out wickling`)".into()));
    match ask {
        Ask::Grant(who) => {
            let list: Vec<&CosExtra> = catalog()
                .companions
                .iter()
                .filter(|e| who.is_none_or(|n| n == e.num))
                .collect();
            let acct = g.account();
            let new = list.iter().filter(|e| bond::grant(acct, &e.id)).count();
            g.econ_save();
            with_session(g, Game::companion_news_now);
            say(match (who, list.first(), new) {
                (Some(_), Some(e), 0) => format!("you had met the {} already", e.name),
                (Some(_), Some(e), _) => format!("met the {}", e.name),
                _ => format!("{new} new companion(s)"),
            })
        }
        Ask::Out(n) => {
            if !g.companion_take_out(n) {
                let id = catalog()
                    .extra(Extra::Companion, n)
                    .map_or("?", |e| e.id.as_str());
                return Err(err(format!(
                    "you haven't met it yet (`companion grant {id}`)"
                )));
            }
            say(
                bond::owned(g.acct(), n).map_or("nobody is out".to_owned(), |e| {
                    format!("the {} comes along", e.name)
                }),
            )
        }
        Ask::Bond(l) => {
            out?;
            g.companion_edit(num, |b| b.xp = companion::xp_of(l));
            say(format!("bond {l}"))
        }
        Ask::Colour(c) => {
            let e = out?;
            let (i, need) = companion::colour(e, &c).map_err(err)?;
            close_enough(g, num, need)?;
            g.companion_edit(num, |b| b.colour = i);
            say(format!("colour: {}", e.colours[usize::from(i)].name))
        }
        Ask::Wear(w) => {
            let (n, need) = companion::wears(out?, &w).map_err(err)?;
            close_enough(g, num, need)?;
            g.companion_edit(num, |b| b.wears = n);
            say(catalog()
                .accessory(n)
                .map_or("wears nothing".to_owned(), |a| format!("wears: {}", a.name)))
        }
        Ask::Name(n) => {
            out?;
            g.companion_edit(num, |b| b.name = n);
            say(format!("name: '{}'", bond::record(g.acct(), num).name))
        }
        Ask::Pet => {
            out?;
            with_session(g, Game::companion_pet);
            Ok(Vec::new())
        }
        Ask::Call => {
            out?;
            with_session(g, Game::companion_call);
            Ok(Vec::new())
        }
        Ask::Where => Ok(g
            .session
            .as_ref()
            .map(Game::companion_where)
            .unwrap_or_default()),
    }
}

fn close_enough(g: &Game, num: u8, need: u8) -> Result<(), String> {
    let level = bond::record(g.acct(), num).level();
    if level < need {
        return Err(format!(
            "companion: that comes with bond {need}, it has {level} (`companion bond {need}`)"
        ));
    }
    Ok(())
}

/// (The table runs this command on the whole game, so that changing a look can show and send it.)
fn with_session(g: &mut Game, f: impl FnOnce(&mut Game, &mut Session)) {
    if let Some(mut s) = g.session.take() {
        f(g, &mut s);
        g.session = Some(s);
    }
}
