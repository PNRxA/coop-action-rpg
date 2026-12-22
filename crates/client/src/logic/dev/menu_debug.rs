//! The dev menu's Debug tab.

use super::menu::{Row, View};
use super::names::Names;
use super::registry::Domain;

pub fn rows(names: &Names, view: &View) -> Vec<Row> {
    let mut v = vec![Row::heading("Debug view")];
    for l in names.list(Domain::View, None) {
        let on = view.layers.contains(&l.id);
        let mut label = l.id.clone();
        if let Some(c) = label.get_mut(..1) {
            c.make_ascii_uppercase();
        }
        v.push(Row::toggle(label, format!("view {}", l.id), on).note(l.label.clone()));
    }
    v.push(Row::action("All layers off", "view all off"));
    v.push(Row::heading("Screen"));
    v.push(Row::toggle("Frame times (F3)", "perf", view.perf));
    v.push(Row::toggle("HUD", "hud", !view.hud_off));
    v.push(
        Row::toggle("Free camera", "freecam", view.freecam)
            .note("move keys, Page Up / Down")
            .closing(),
    );
    v.push(Row::action("Take a picture", "shot").note("without this menu"));
    v.push(Row::heading("Information"));
    v.push(Row::action("Where am I", "where"));
    v.push(Row::action("Engine warnings and errors", "log"));
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::dev::debugview::LAYERS;
    use crate::logic::dev::menu::Control;
    use crate::logic::dev::names::Named;

    #[test]
    fn every_layer_has_a_toggle_that_shows_its_state() {
        let mut n = Names::default();
        n.set(
            Domain::View,
            LAYERS.iter().map(|l| Named::new(l.0, l.1)).collect(),
        );
        let v = View {
            layers: ["ai".to_owned()].into(),
            ..Default::default()
        };
        let r = rows(&n, &v);
        for (id, _) in LAYERS {
            let row = r.iter().find(|r| r.line == format!("view {id}")).unwrap();
            assert_eq!(row.control, Control::Toggle(id == "ai"));
        }
        let hud = r.iter().find(|r| r.line == "hud").unwrap();
        assert_eq!(hud.control, Control::Toggle(true));
    }
}
