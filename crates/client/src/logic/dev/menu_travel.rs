//! The dev menu's Travel tab.

use super::menu::{Row, View};
use super::names::{Named, Names};
use super::registry::Domain;

/// (value, label) pairs for a choice row.
fn options(list: &[Named]) -> Vec<(String, String)> {
    list.iter()
        .map(|n| (n.id.clone(), n.label.clone()))
        .collect()
}

pub fn rows(names: &Names, view: &View) -> Vec<Row> {
    if !view.playing {
        return vec![
            Row::action("Play", "play")
                .note("a solo game with this character")
                .closing(),
        ];
    }
    let mut out = Vec::new();

    // Zones by biome, in the order the biomes first come up.
    let zones = names.list(Domain::Zone, None);
    let mut groups: Vec<&str> = Vec::new();
    for z in zones {
        if !groups.contains(&z.group.as_str()) {
            groups.push(&z.group);
        }
    }
    for g in groups {
        out.push(Row::heading(g));
        for z in zones.iter().filter(|z| z.group == g) {
            let entries = names.list(Domain::Entry, Some(&z.id));
            let row = if entries.len() > 1 {
                Row::choice(&z.label, format!("tp {} {{}}", z.id), options(entries))
            } else {
                Row::action(&z.label, format!("tp {}", z.id))
            };
            let here = if z.id == view.zone { ", here" } else { "" };
            out.push(row.note(format!("{}{here}", z.note)).closing());
        }
    }

    out.push(Row::heading("Bosses"));
    for b in names.list(Domain::Boss, None) {
        out.push(
            Row::action(format!("Fight {}", b.label), format!("boss {}", b.id))
                .note(&b.note)
                .closing(),
        );
    }

    out.push(Row::heading("Shrines"));
    let shrines = options(names.list(Domain::Shrine, None));
    if !shrines.is_empty() {
        out.push(Row::choice("Shrine", "shrine {}", shrines).closing());
    }

    out.push(Row::heading("Lantern Trials"));
    // Rules and modifier are one choice: a row holds one value.
    let mut how: Vec<(String, String)> = [
        ("auto none", "plain"),
        ("solo none", "solo rules"),
        ("party none", "party rules"),
        ("auto featured", "this week's modifier"),
    ]
    .map(|(v, l)| (v.to_owned(), l.to_owned()))
    .to_vec();
    how.extend(
        names
            .list(Domain::Modifier, None)
            .iter()
            .map(|m| (format!("auto {}", m.id), m.label.clone())),
    );
    out.push(Row::action("This week's featured trial", "trial featured").closing());
    for t in names.list(Domain::Trial, None) {
        out.push(Row::choice(&t.label, format!("trial {} {{}}", t.id), how.clone()).closing());
    }
    out.push(Row::action("Ring the bell", "trial_begin").closing());
    out.push(Row::action("Leave the trial", "trial_leave").closing());

    out.push(Row::heading("The Sounding"));
    let fathoms = (1.0, 40.0, 1.0);
    out.push(
        Row::number("New dive at fathom", "sounding {}", 1.0, fathoms)
            .note("every 5th is a landing")
            .closing(),
    );
    out.push(
        Row::number("Same dive every time", "sounding {} 2900:1", 6.0, fathoms)
            .note("seed 2900:1")
            .closing(),
    );

    out.push(Row::heading("Lodgings"));
    out.push(Row::action("Your lodging", "lodge home").closing());
    out.push(
        Row::choice(
            "Sample room",
            "lodge {}",
            ["cosy", "sparse", "themed"]
                .map(|n| (n.to_owned(), n.to_owned()))
                .to_vec(),
        )
        .note("nothing is saved")
        .closing(),
    );

    out.push(Row::heading("Game"));
    out.push(Row::action("Visit every zone once", "tpall").closing());
    out.push(Row::action("Back to the title screen", "title").closing());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> Names {
        let mut n = Names::default();
        n.set(
            Domain::Zone,
            vec![
                Named::new("hub", "Lanternrest")
                    .grouped("Ruins")
                    .noted("level 1"),
                Named::new("cave", "Cave")
                    .grouped("Crystal")
                    .noted("level 9"),
                Named::new("well", "Well").grouped("Ruins").noted("level 2"),
            ],
        );
        n.set_entries(
            "hub",
            vec![Named::new("spawn", "start"), Named::new("1", "from Well")],
        );
        n.set_entries("cave", vec![Named::new("spawn", "start")]);
        n.set(
            Domain::Boss,
            vec![Named::new("colossus", "Lantern Colossus")],
        );
        n.set(Domain::Trial, vec![Named::new("vault", "Vault")]);
        n.set(Domain::Modifier, vec![Named::new("thin_air", "Thin Air")]);
        n
    }

    #[test]
    fn zones_stand_under_their_biome_with_their_entries() {
        let view = View {
            playing: true,
            zone: "hub".into(),
            ..Default::default()
        };
        let mut r = rows(&names(), &view);
        let labels: Vec<&str> = r.iter().map(|r| r.label.as_str()).take(5).collect();
        assert_eq!(labels, ["Ruins", "Lanternrest", "Well", "Crystal", "Cave"]);
        assert_eq!(r[1].note, "level 1, here");
        r[1].adjust(1);
        assert_eq!(r[1].command(), "tp hub 1");
        assert_eq!(r[4].command(), "tp cave");
        let has = |line: &str| r.iter().any(|x| x.command() == line);
        assert!(has("boss colossus") && has("trial vault auto none") && has("sounding 6 2900:1"));
    }

    #[test]
    fn the_title_screen_only_offers_a_game() {
        let r = rows(&names(), &View::default());
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].command(), "play");
    }
}
