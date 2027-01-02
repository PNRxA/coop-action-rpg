//! Text for the quest log, the HUD tracker and toasts.

use super::data::{ObjKind, Objective, QuestDef, Rewards};
use super::state::QuestProgress;

/// Replaces `{action}` tokens (input action names, e.g. `{jump}`) with `key(action)`.
pub fn fill_keys(text: &str, key: &dyn Fn(&str) -> String) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('{') {
        out.push_str(&rest[..i]);
        match rest[i + 1..].find('}') {
            Some(j) => {
                let name = &rest[i + 1..i + 1 + j];
                if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    out.push_str(&key(name));
                } else {
                    out.push_str(&rest[i..i + 2 + j]);
                }
                rest = &rest[i + 2 + j..];
            }
            None => {
                out.push_str(&rest[i..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}

/// `"Defeat Shellgrubs 2/3"`, `"Talk to Wick"`, `"(optional) Pogo off a foe"`.
pub fn objective_line(o: &Objective, count: u32) -> String {
    let mut s = String::new();
    if o.optional {
        s.push_str("(optional) ");
    }
    s.push_str(&o.text);
    if o.count > 1 {
        s.push_str(&format!(" {}/{}", count.min(o.count), o.count));
    }
    s
}

/// How many of a thing are in the bag and in the stash.
pub type Held<'a> = &'a dyn Fn(u16) -> (u32, u32);

/// What of the `need` things somebody wants is there already. Only the bag counts for them, so what
/// lies in the stash is said as long as it takes some of it.
pub fn held_note(need: u32, (bag, stash): (u32, u32)) -> Option<String> {
    match (bag, stash) {
        (0, 0) => None,
        (b, _) if b >= need => Some("you have them".to_owned()),
        (0, s) => Some(format!("{s} in your stash")),
        (b, 0) => Some(format!("{b} in your bag")),
        (b, s) => Some(format!("{b} in your bag, {s} in your stash")),
    }
}

/// Objective lines of the current step with done flags.
pub fn step_lines(q: &QuestDef, p: &QuestProgress, held: Held) -> Vec<(String, bool, bool)> {
    let Some(step) = q.steps.get(p.step) else {
        return Vec::new();
    };
    step.objectives
        .iter()
        .enumerate()
        .map(|(i, o)| {
            let c = p.counts.get(i).copied().unwrap_or(0);
            let mut line = objective_line(o, c);
            if let ObjKind::Deliver { item, .. } = &o.kind
                && c < o.count
                && let Some(note) = held_note(o.count - c, held(*item))
            {
                line.push_str(&format!(" ({note})"));
            }
            (line, c >= o.count, o.optional)
        })
        .collect()
}

/// Reward summary lines (item names through `item_name`, titles / dyes through `pretty`).
pub fn reward_lines(
    r: &Rewards,
    item_name: &dyn Fn(u16) -> String,
    skill_name: &dyn Fn(&str) -> String,
    pretty: &dyn Fn(&str, &str) -> String,
) -> Vec<String> {
    let mut v = Vec::new();
    if r.coins > 0 {
        v.push(format!("{} coins", r.coins));
    }
    for (item, n) in &r.items {
        if *n > 1 {
            v.push(format!("{} x{n}", item_name(*item)));
        } else {
            v.push(item_name(*item));
        }
    }
    for x in &r.xp {
        v.push(format!("{} XP", skill_name(&x.skill)));
    }
    if let Some(t) = &r.title {
        v.push(format!("Title: {}", pretty("title", t)));
    }
    if let Some(d) = &r.dye {
        v.push(format!("Dye: {}", pretty("dye", d)));
    }
    if let Some(w) = &r.waypoint {
        v.push(format!("Waypoint: {}", pretty("zone", w)));
    }
    v
}
