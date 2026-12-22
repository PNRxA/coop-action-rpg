//! The dev menu's Quests tab.

use super::menu::{Row, View};
use super::menu_character::grouped;
use super::names::{Named, Names};
use super::registry::Domain;

pub fn rows(names: &Names, view: &View) -> Vec<Row> {
    let mut v = Vec::new();
    grouped(&mut v, names.list(Domain::Quest, None), |q| quest(q, view));
    v.push(Row::heading("Talk to"));
    for n in names.list(Domain::Npc, None) {
        v.push(
            Row::action(&n.label, format!("talk {}", n.id))
                .note(&n.group)
                .closing(),
        );
    }
    v.push(Row::heading("Hints"));
    v.push(Row::action("Show every hint again", "hint all"));
    for h in names.list(Domain::Hint, None) {
        v.push(
            Row::action(&h.label, format!("hint {}", h.id))
                .note(&h.group)
                .closing(),
        );
    }
    v
}

fn quest(q: &Named, view: &View) -> Row {
    let steps = view.quest_steps.get(&q.id).copied().unwrap_or(1).max(1);
    let mut options: Vec<(String, String)> = (1..=steps)
        .map(|s| (format!("active {s}"), format!("step {s}/{steps}")))
        .collect();
    options.push(("done".into(), "done".into()));
    options.push(("none".into(), "not started".into()));
    let state = view.quests.get(&q.id).map_or("", String::as_str);
    Row::choice(&q.label, format!("quest {} {{}}", q.id), options).note(state)
}
