//! How strong the foes of a place are, said where one chooses the way.

use super::party::far_above;
use super::zone::ZoneDef;

/// The level of a zone's foes, as dark as the world is now. None: nobody to fight lives there.
pub fn foes(z: &ZoneDef) -> Option<u16> {
    (z.miniboss.is_some() || !z.enemy_spawns().is_empty()).then(|| super::dusk::foe_level(&z.id))
}

/// By its name on the map: "14", or "14!" far above somebody of Combat level `mine`.
pub fn level(z: &ZoneDef, mine: u16) -> Option<String> {
    let f = foes(z)?;
    let far = if far_above(f, mine) { "!" } else { "" };
    Some(format!("{f}{far}"))
}

/// In the map's list: "Hollow Drop 14", or "Hollow Drop 14!" far above somebody of Combat level `mine`.
pub fn on_chart(z: &ZoneDef, mine: u16) -> String {
    level(z, mine).map_or(z.name.clone(), |l| format!("{} {l}", z.name))
}

/// In a list: "Hollow Drop (foes 14)", or "Hollow Drop (foes 14!)" far above one.
pub fn in_list(z: &ZoneDef, mine: u16) -> String {
    match foes(z) {
        Some(f) if far_above(f, mine) => format!("{} (foes {f}!)", z.name),
        Some(f) => format!("{} (foes {f})", z.name),
        None => z.name.clone(),
    }
}

/// In a place's brackets: "Hollow Drop, foes 14!".
pub fn beside(z: &ZoneDef, mine: u16) -> String {
    in_list(z, mine).replace(" (", ", ").replace(')', "")
}

/// A line with [`in_list`] in it, for the ear.
pub fn aloud(line: &str) -> String {
    line.replace("!)", ", far above you)")
        .replace("(foes ", "(foes level ")
        .replace(", foes ", ", foes level ")
}

/// In a sentence, and for the ear: "Hollow Drop, foes level 14, far above your 3".
pub fn in_words(z: &ZoneDef, mine: u16) -> String {
    match foes(z) {
        Some(f) if far_above(f, mine) => {
            format!("{}, foes level {f}, far above your {mine}", z.name)
        }
        Some(f) => format!("{}, foes level {f}", z.name),
        None => z.name.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::world::WorldDef;

    fn levels() -> WorldDef {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
        WorldDef::load_dir(&dir).unwrap_or_else(|e| panic!("{}", e.join("\n")))
    }

    #[test]
    fn a_place_says_how_strong_its_foes_are() {
        let w = levels();
        let drop = w.zone("hollow_drop").unwrap();
        assert_eq!(on_chart(drop, 3), "Hollow Drop 14!");
        assert_eq!(on_chart(drop, 6), "Hollow Drop 14");
        assert_eq!(in_list(drop, 3), "Hollow Drop (foes 14!)");
        assert_eq!(beside(drop, 3), "Hollow Drop, foes 14!");
        assert_eq!(
            in_words(drop, 3),
            "Hollow Drop, foes level 14, far above your 3"
        );
        assert_eq!(
            aloud("Travel: Hollow Drop (foes 14!)"),
            "Travel: Hollow Drop (foes level 14, far above you)"
        );
        // Nobody to fight, nothing to say.
        assert_eq!(on_chart(w.zone("hub").unwrap(), 1), "Lanternrest");
        assert_eq!(in_list(w.zone("lantern_quay").unwrap(), 1), "Lantern Quay");
        // Who can train no further isn't warned.
        assert_eq!(
            on_chart(w.zone("clock_case").unwrap(), 50),
            "The Clock Case 72"
        );
    }
}
