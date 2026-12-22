//! The dev menu's World tab.

use super::menu::{Row, View};
use super::names::Names;
use super::registry::Domain;

pub fn rows(names: &Names, view: &View) -> Vec<Row> {
    let c = &view.cheats;
    let mut out = vec![
        Row::heading("Enemies"),
        Row::action("Kill all", "kill all"),
        Row::action("Kill those near", "kill near"),
        Row::action("Wake the fallen here", "respawn"),
        Row::action("Rest (the world's fallen return)", "rest"),
        Row::toggle("Freeze enemies", "freeze", c.freeze_ai),
        Row::action("Open gates and levers", "open"),
    ];
    if view.boss_phases > 0 {
        out.push(Row::heading("Boss"));
        for n in 1..=view.boss_phases {
            out.push(
                Row::action(format!("Skip to phase {n}"), format!("phase {n}")).note(if n == 1 {
                    "the fight starts over"
                } else {
                    ""
                }),
            );
        }
    }

    out.push(Row::heading("World events"));
    for e in names.list(Domain::Event, None) {
        out.push(Row::choice(
            &e.label,
            format!("event {} {{}}", e.id),
            [
                ("start", "start here"),
                ("advance", "a quarter further"),
                ("end", "end"),
            ]
            .map(|(v, l)| (v.to_owned(), l.to_owned()))
            .to_vec(),
        ));
    }

    out.push(Row::heading("Trials and weeks"));
    out.push(Row::number(
        "Trial clock (seconds)",
        "trialtime {}",
        300.0,
        (0.0, 900.0, 30.0),
    ));
    out.push(Row::choice(
        "Week",
        "week {}",
        [("now", "the real one"), ("+1", "next"), ("+2", "in two")]
            .map(|(v, l)| (v.to_owned(), l.to_owned()))
            .to_vec(),
    ));

    out.push(Row::heading("Time"));
    out.push(Row::number(
        "Game speed",
        "timescale {}",
        c.time,
        (0.25, 4.0, 0.25),
    ));
    out.push(Row::toggle("Pause", "pause", c.paused));
    out.push(Row::action("One frame", "step"));

    // One row per enemy: how many and which rank are one choice.
    let how: Vec<(String, String)> = [1, 3, 5, 10, 25]
        .into_iter()
        .flat_map(|n| {
            [
                (format!("{n} normal"), n.to_string()),
                (format!("{n} elite"), format!("{n} elite")),
            ]
        })
        .collect();
    let mut group = "";
    for e in names.list(Domain::Enemy, None) {
        if group != e.group {
            group = &e.group;
            out.push(Row::heading(format!("Spawn: {group}")));
        }
        let line = format!("spawn {}", e.id);
        out.push(if group == "Boss" {
            Row::action(&e.label, line).note("no arena, no minions")
        } else {
            Row::choice(&e.label, format!("{line} {{}}"), how.clone())
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::dev::names::Named;

    #[test]
    fn enemies_events_and_phases_become_rows() {
        let mut n = Names::default();
        n.set(
            Domain::Enemy,
            vec![
                Named::new("colossus", "Lantern Colossus").grouped("Boss"),
                Named::new("shellgrub", "Shellgrub").grouped("Crawler"),
            ],
        );
        n.set(Domain::Event, vec![Named::new("rush", "Glowfall")]);
        let view = View {
            playing: true,
            boss_phases: 3,
            ..Default::default()
        };
        let mut r = rows(&n, &view);
        let has = |r: &[Row], line: &str| r.iter().any(|x| x.command() == line);
        assert!(has(&r, "spawn colossus") && has(&r, "spawn shellgrub 1 normal"));
        assert!(has(&r, "event rush start") && has(&r, "phase 3") && !has(&r, "phase 4"));
        assert!(has(&r, "timescale 1"));
        let grub = r.last_mut().unwrap();
        grub.adjust(1);
        assert_eq!(grub.command(), "spawn shellgrub 1 elite");
        assert!(!has(&rows(&n, &View::default()), "phase 1"));
    }
}
