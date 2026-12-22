//! The dev menu's Network tab.

use super::bots::{KINDS, MAX_BOTS};
use super::menu::{Row, View};
use super::names::Names;

/// Connections to try: (label, latency, jitter, loss).
const PRESETS: [(&str, u32, u32, u32); 4] = [
    ("Good broadband", 20, 5, 0),
    ("Far away", 90, 15, 0),
    ("Bad wifi", 60, 60, 3),
    ("Awful", 200, 80, 8),
];

pub fn rows(_names: &Names, view: &View) -> Vec<Row> {
    let mut v = vec![
        Row::heading("Simulated connection (this client, each way)"),
        Row::toggle("Off", "netsim off", view.net == (0, 0, 0)),
    ];
    for (label, l, j, p) in PRESETS {
        v.push(
            Row::toggle(label, format!("netsim {l} {j} {p}"), view.net == (l, j, p))
                .note(format!("{l} ms +{j}, {p} % lost")),
        );
    }
    let (l, j, p) = view.net;
    v.push(Row::number(
        "Latency (ms)",
        format!("netsim {{}} {j} {p}"),
        l as f32,
        (0.0, 500.0, 25.0),
    ));
    v.push(Row::number(
        "Jitter (ms)",
        format!("netsim {l} {{}} {p}"),
        j as f32,
        (0.0, 300.0, 15.0),
    ));
    v.push(Row::number(
        "Loss (%)",
        format!("netsim {l} {j} {{}}"),
        p as f32,
        (0.0, 30.0, 1.0),
    ));
    v.push(Row::heading("Connection"));
    if view.online {
        v.push(Row::action("Drop it and join again", "reconnect").closing());
        v.push(Row::action("Drop it, play on offline", "disconnect"));
    } else {
        v.push(
            Row::action("Start a server here and join it", "serve")
                .note("needs coop-server")
                .closing(),
        );
        v.push(Row::action("Join the last server again", "reconnect").closing());
    }
    v.push(Row::heading("Local bots"));
    for kind in KINDS {
        v.push(
            Row::number(
                match kind {
                    "fight" => "Fighters",
                    "pilot" => "Pilots",
                    "monkey" => "Monkeys",
                    _ => "Wanderers",
                },
                format!("bots {{}} {kind}"),
                view.bots.max(1) as f32,
                (1.0, MAX_BOTS as f32, 1.0),
            )
            .note(match kind {
                "fight" => "attack and cast",
                "pilot" => "play like a person",
                "monkey" => "random keys",
                _ => "run about",
            }),
        );
    }
    v.push(Row::action("Send them home", "bots 0").note(format!("{} here", view.bots)));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::dev::menu::Control;

    #[test]
    fn rows_keep_the_other_conditions_when_one_changes() {
        let v = View {
            net: (90, 15, 2),
            ..Default::default()
        };
        let r = rows(&Names::default(), &v);
        let line = |label: &str| r.iter().find(|r| r.label == label).unwrap().command();
        assert_eq!(line("Latency (ms)"), "netsim 90 15 2");
        assert_eq!(line("Loss (%)"), "netsim 90 15 2");
        assert_eq!(line("Awful"), "netsim 200 80 8");
        assert_eq!(line("Fighters"), "bots 1 fight");
        let off = r.iter().find(|r| r.label == "Off").unwrap();
        assert_eq!(off.control, Control::Toggle(false));
    }

    #[test]
    fn what_needs_a_connection_shows_only_with_one() {
        let has = |online: bool, line: &str| {
            let v = View {
                online,
                ..Default::default()
            };
            rows(&Names::default(), &v).iter().any(|r| r.line == line)
        };
        assert!(has(true, "disconnect") && !has(false, "disconnect"));
        assert!(has(false, "serve") && !has(true, "serve"));
    }
}
