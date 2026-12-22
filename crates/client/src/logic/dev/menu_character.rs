//! The dev menu's Character tab.

use super::menu::{Row, View};
use super::names::{Named, Names};
use super::registry::Domain;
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
    v.push(Row::heading("Start over"));
    v.push(
        Row::action("New character, same name and look", "reset confirm")
            .note("a backup is made first"),
    );
    v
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
        for h in ["Weapon skills", "Professions", "Relics"] {
            assert_eq!(rows.iter().filter(|r| r.key == format!("# {h}")).count(), 1);
        }
    }
}
