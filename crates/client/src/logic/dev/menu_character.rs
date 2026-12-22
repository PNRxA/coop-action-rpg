//! The dev menu's Character tab.

use super::menu::{Row, View};
use super::names::{Named, Names};
use super::registry::Domain;
use crate::logic::companion::bond::MAX_LEVEL;
use crate::logic::skills::skills;

pub fn rows(names: &Names, view: &View) -> Vec<Row> {
    let max = f32::from(skills().max_level);
    let level = |v: u16| f32::from(v.max(1));
    let c = &view.cheats;
    let mut v = vec![
        Row::heading("Cheats"),
        Row::toggle("God mode", "god", c.god).note("nothing hurts you"),
        Row::toggle("Infinite kindle and tonics", "infinite", c.infinite),
        Row::toggle("One-hit kills", "onehit", c.one_hit),
        Row::toggle("No cooldowns", "nocooldown", c.no_cooldown),
        Row::toggle("Noclip", "noclip", c.noclip).note("fly through walls"),
        Row::number("Move speed", "speed {}", c.speed, (0.25, 5.0, 0.25)),
        Row::action("All cheats off", "cheats off"),
        Row::heading("Health"),
        Row::action("Heal", "heal"),
        Row::action("Refill", "refill").note("HP, kindle, tonics, cooldowns"),
        Row::action("Get up", "revive").note("when down"),
        Row::action("Lose 10 HP", "hurt 10"),
        Row::action("Drop to 0 HP", "die"),
        Row::heading("Level and money"),
        Row::number(
            "Combat level",
            "level {}",
            level(view.combat_level),
            (1.0, max, 1.0),
        )
        .note(format!("now {}", view.combat_level)),
        Row::number("Every skill", "skill all {}", 20.0, (1.0, max, 1.0)),
        Row::number("Every profession", "prof all {}", 20.0, (1.0, max, 1.0)),
        Row::action("Spend all skill points", "spend"),
        Row::action("Take all skill points back", "respec"),
        amounts("Coins", "coins {}").note(format!("now {}", view.coins)),
        amounts("Trial seals", "seals {}").note(format!("now {}", view.seals)),
    ];
    grouped(&mut v, names.list(Domain::Skill, None), |s| {
        let now = view.skills.get(&s.id).copied().unwrap_or(1);
        Row::number(
            &s.label,
            format!("skill {} {{}}", s.id),
            level(now),
            (1.0, max, 1.0),
        )
        .note(format!("now {now}"))
    });
    v.push(Row::heading("Abilities"));
    v.push(Row::action(
        "Learn all, and both movement unlocks",
        "learn all",
    ));
    for a in names.list(Domain::Ability, None) {
        v.push(Row::action(&a.label, format!("learn {}", a.id)));
    }
    v.push(Row::heading("Relics"));
    v.push(Row::action("Take all relics off", "relic none"));
    for r in names.list(Domain::Relic, None) {
        v.push(Row::action(&r.label, format!("relic {}", r.id)).note(&r.group));
    }
    companions(&mut v, names, view);
    v.push(Row::heading("Start over"));
    v.push(
        Row::action("New character, same name and look", "reset confirm")
            .note("a backup is made first"),
    );
    v
}

/// Each companion comes along when picked (and is met, if it wasn't); then who is out: its bond.
fn companions(v: &mut Vec<Row>, names: &Names, view: &View) {
    let out = view.companion_out.as_deref();
    let level = out.and_then(|id| view.companions.get(id)).copied();
    v.push(Row::heading("Companions"));
    v.push(Row::action("Meet all of them", "companion grant all"));
    v.push(Row::action("Send home", "companion out none"));
    let next = (level.unwrap_or(1) + 1).min(MAX_LEVEL);
    let now = level.map_or("nobody is out".to_owned(), |l| format!("now {l}"));
    let mut plus = Row::action("Bond +1", format!("companion bond {next}")).note(now);
    // (Its line changes with every use; the focus stays.)
    plus.key = "companion bond +1".into();
    v.push(plus);
    v.push(Row::action(
        "Bond to the top",
        format!("companion bond {MAX_LEVEL}"),
    ));
    for c in names.list(Domain::Companion, Some("grant")) {
        if c.id == "all" {
            continue;
        }
        let note = match view.companions.get(&c.id) {
            Some(l) if out == Some(&c.id) => format!("out, bond {l}"),
            Some(l) => format!("bond {l}"),
            None => String::new(),
        };
        let line = format!("companion grant {0}; companion out {0}", c.id);
        v.push(Row::action(&c.label, line).note(note));
    }
}

fn amounts(label: &str, line: &str) -> Row {
    let options = ["0", "100", "1000", "10000", "100000"];
    Row::choice(
        label,
        line,
        options.map(|n| (n.to_owned(), n.to_owned())).into(),
    )
}

/// A row per name under its group's heading (groups in the order they first come up).
pub(super) fn grouped(v: &mut Vec<Row>, list: &[Named], row: impl Fn(&Named) -> Row) {
    let mut groups: Vec<&str> = Vec::new();
    for n in list {
        if !groups.contains(&n.group.as_str()) {
            groups.push(&n.group);
        }
    }
    for g in groups {
        if !g.is_empty() {
            v.push(Row::heading(g));
        }
        v.extend(list.iter().filter(|n| n.group == g).map(&row));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_show_the_character_as_it_is() {
        let mut names = Names::default();
        super::super::content::fill(&mut names);
        let mut view = View {
            combat_level: 12,
            ..Default::default()
        };
        view.cheats.god = true;
        view.skills.insert("stride".into(), 7);
        let rows = rows(&names, &view);
        let find = |line: &str| rows.iter().find(|r| r.line == line).unwrap();
        assert_eq!(find("level {}").command(), "level 12");
        assert_eq!(find("skill stride {}").command(), "skill stride 7");
        assert_eq!(
            find("god").control,
            super::super::menu::Control::Toggle(true)
        );
        // Companions: who is out, and one more level of bond than now.
        let line = |key: &str| rows.iter().find(|r| r.key == key).unwrap().command();
        assert_eq!(line("companion bond +1"), "companion bond 2");
        assert_eq!(find("companion bond 10").label, "Bond to the top");
        view.companions = [("wickling".into(), 6), ("spark".into(), 1)].into();
        view.companion_out = Some("wickling".into());
        let after = super::rows(&names, &view);
        let row = |key: &str| after.iter().find(|r| r.key == key).unwrap();
        assert_eq!(row("companion bond +1").command(), "companion bond 7");
        let of = |id: &str| row(&format!("companion grant {id}; companion out {id}"));
        assert_eq!(of("wickling").note, "out, bond 6");
        assert_eq!(of("spark").note, "bond 1");
        assert_eq!(of("vigil_owl").note, "");
        for h in ["Weapon skills", "Professions", "Relics", "Companions"] {
            assert_eq!(rows.iter().filter(|r| r.key == format!("# {h}")).count(), 1);
        }
    }
}
