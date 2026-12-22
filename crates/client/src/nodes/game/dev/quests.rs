//! Quest commands: states and flags (the rules: `logic/dev/quest_setup.rs`), hints, dialogues.

use super::{Command, Out, say};
use crate::logic::dev::menu::View;
use crate::logic::dev::quest_setup::{self, Want};
use crate::logic::dev::registry::{opt, req};
use crate::logic::dev::{Args, Domain, Kind, Names, Section, Spec};
use crate::logic::quests::data::Effect;
use crate::logic::quests::quests;
use crate::nodes::game::{Game, Session};

const fn spec(name: &'static str, about: &'static str) -> Spec {
    Spec::new(name, Section::Quests, about)
}

pub(super) const COMMANDS: &[Command] = &[
    Command::session(
        spec("quests", "Lists every quest and where you are in it").harmless(),
        list,
    ),
    Command::session(
        spec("quest", "Puts a quest into a state, with the story before it to match")
            .args(&[
                req("quest", Kind::Name(Domain::Quest)),
                req("state", Kind::Word(&["none", "active", "done"])),
                opt("step", Kind::Int(1, 99)),
            ])
            .more("What the story has before it is finished, what comes later in the main story is undone, and who stands where follows at once. No rewards. A step whose goals are already met moves on by itself.")
            .examples(&["quest shardcrown active 2", "quest embers_home done"]),
        quest,
    ),
    Command::session(
        spec("flag", "Sets or clears a story flag; without a name, lists the ones set")
            .args(&[opt("name", Kind::Text), opt("on", Kind::OnOff)]),
        flag,
    ),
    Command::session(
        spec("hint", "Shows a hint card again and forgets it was seen, or forgets all of them")
            .args(&[req("hint", Kind::NameOr(Domain::Hint, &["all"]))]),
        |g, _, a| {
            let id = a.need("hint");
            if id == "all" {
                let n = g.character.hints.seen.len();
                g.character.hints.seen.clear();
                g.save_character_soon();
                return say(format!("{n} hint(s) forgotten: each shows again at its moment"));
            }
            g.character.hints.seen.remove(id);
            g.save_character_soon();
            g.hints_show(id, false);
            say(format!("hint {id}"))
        },
    ),
    Command::session(
        spec("talk", "Talks to someone wherever they are, as if you had never met")
            .args(&[req("npc", Kind::Name(Domain::Npc))]),
        talk,
    ),
];

pub(super) fn names(_g: &Game, _n: &mut Names) {
    // `content::fill` (called by `character::names`) lists them.
}

pub(super) fn view(g: &Game, v: &mut View) {
    for q in quests().quests.values() {
        v.quests
            .insert(q.id.clone(), quest_setup::state(&g.character.quests, q));
        v.quest_steps.insert(q.id.clone(), q.steps.len());
    }
}

fn list(g: &mut Game, _: &mut Session, _: &Args) -> Out {
    let mut all: Vec<_> = quests().quests.values().collect();
    all.sort_by_key(|q| (q.kind, q.order, q.id.clone()));
    let q = &g.character.quests;
    Ok(all
        .into_iter()
        .map(|d| format!("{}: {} ({})", d.id, quest_setup::state(q, d), d.name))
        .collect())
}

fn quest(g: &mut Game, s: &mut Session, a: &Args) -> Out {
    let cat = quests();
    let id = a.need("quest").to_owned();
    let step = a.int("step");
    let want = match a.need("state") {
        "active" => Want::Active(step.unwrap_or(1) as usize - 1),
        _ if step.is_some() => return Err("quest: only an active quest has a step".into()),
        "done" => Want::Done,
        _ => Want::None,
    };
    let ch = quest_setup::set(&mut g.character.quests, cat, &id, want)
        .map_err(|e| format!("quest: {e}"))?;
    // A dialogue open now may be about what just changed.
    g.quests_close_dialogue(s);
    for b in &ch.bosses {
        g.character.record_boss_defeat(b);
    }
    let mut out = Vec::new();
    if let Some(next) = ch.start {
        g.quests_effect(s, &Effect::Start(next.clone()));
        out.push(format!("next: {next}"));
    }
    if !ch.unmet.is_empty() {
        out.push(format!("play would also ask for: {}", ch.unmet.join(", ")));
    }
    g.quests_refresh(s);
    g.save_character();
    let state = cat
        .quest(&id)
        .map_or_else(String::new, |d| quest_setup::state(&g.character.quests, d));
    out.insert(0, format!("{id}: {state}"));
    Ok(out)
}

fn flag(g: &mut Game, s: &mut Session, a: &Args) -> Out {
    let Some(name) = a.str("name").map(str::to_owned) else {
        let set: Vec<String> = g.character.quests.flags.iter().cloned().collect();
        return say(if set.is_empty() {
            "no flags set".to_owned()
        } else {
            format!("set: {}", set.join(", "))
        });
    };
    let known = quest_setup::known_flags(quests());
    let flags = &mut g.character.quests.flags;
    let on = a.toggle("on", flags.contains(&name));
    if !known.contains(&name) && !flags.contains(&name) {
        return Err(format!(
            "flag: nothing sets `{name}`: expected one of {}",
            known.into_iter().collect::<Vec<_>>().join(", ")
        ));
    }
    if on {
        flags.insert(name.clone());
    } else {
        flags.remove(&name);
    }
    g.quests_refresh(s);
    g.save_character_soon();
    say(format!("flag {name} {}", if on { "on" } else { "off" }))
}

fn talk(g: &mut Game, s: &mut Session, a: &Args) -> Out {
    let npc = a.need("npc");
    g.quests_close_dialogue(s);
    g.character.quests.talked.remove(npc);
    if g.quests_talk_to(s, npc) {
        say(format!("talking to {npc}"))
    } else {
        Err(format!("talk: {npc} has nothing to say now"))
    }
}
