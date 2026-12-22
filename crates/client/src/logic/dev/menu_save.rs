//! The dev menu's Save tab.

use super::menu::{Row, View};
use super::menu_character::grouped;
use super::names::Names;
use super::registry::Domain;

/// The snapshot the quick rows use.
const QUICK: &str = "quick";

pub fn rows(names: &Names, _view: &View) -> Vec<Row> {
    let snapshots = names.list(Domain::Snapshot, None);
    let mut v = vec![
        Row::heading("Keep this moment"),
        Row::action("Quick save", format!("snapshot save {QUICK}")).note("replaces the last one"),
    ];
    if snapshots.iter().any(|s| s.id == QUICK) {
        v.push(Row::action("Quick load", format!("snapshot load {QUICK}")).closing());
    }
    v.push(Row::action("Save under a new name", "snapshot save").note("named after the time"));
    grouped(&mut v, snapshots, |s| {
        let mut r = Row::choice(
            &s.id,
            "{}",
            vec![
                (format!("snapshot load {}", s.id), "load".into()),
                (format!("export {}", s.id), "export to a file".into()),
                (format!("snapshot delete {}", s.id), "delete".into()),
            ],
        )
        .note(&s.label);
        r.key = format!("snapshot {}", s.id);
        r
    });
    v.push(Row::heading("Test characters"));
    for t in names.list(Domain::TestSave, None) {
        v.push(
            Row::action(&t.label, format!("testsave {}", t.id))
                .note(&t.id)
                .closing(),
        );
    }
    v
}
