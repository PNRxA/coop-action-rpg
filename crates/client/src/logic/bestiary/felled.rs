//! The line under "You fell": whose blow it was, and what the book says to do about it. No more than
//! the foe's own page shows at that moment: with the first meeting its first blow, after a win all of them.

use super::page::scenes;
use super::{Entry, Step, of};
use crate::logic::compendium::Compendium;
use crate::logic::enemy_ai::champion::attack_id;
use crate::logic::enemy_ai::{EnemyDef, projectile_def, projectile_id};

/// Whose shot belongs to which blow, where a foe has several blows: (foe, shot, blows). Champions say so
/// themselves (`MoveDef::proj`), whoever has one blow needs no line.
const SHOTS: &[(&str, &str, &[&str])] = &[
    ("colossus", "shockwave", &["slam"]),
    ("colossus", "slam", &["slam"]),
    ("colossus", "orb", &["volley"]),
    ("colossus", "shard", &["shards"]),
    ("kilnwraith", "slam", &["leap"]),
    ("kilnwraith", "shockwave", &["leap"]),
    ("kilnwraith", "ember_trail", &["dash"]),
    ("kilnwraith", "ember_bolt", &["fan", "perch"]),
    ("reelhook", "gale_hook", &["hook"]),
    ("hushpiper", "hush_pulse", &["hush"]),
    ("soughmother", "gale_lance", &["lances"]),
    ("soughmother", "gale_debris", &["shards"]),
    ("soughmother", "squall_wave", &["squall", "inhale"]),
    ("inkcuttle", "ink_bolt", &["ink_spit"]),
    ("inkcuttle", "ink_cloud", &["jet"]),
    ("oarsman", "oar_wave", &["overhead"]),
    ("ferrymaster", "oar_wave", &["overhead"]),
    ("ferrymaster", "ferry_lamp", &["throw"]),
    ("brinechoir", "salt_puff", &["puff"]),
    ("falselight", "beam", &["beam"]),
    ("falselight", "barnacle", &["barnacles"]),
    ("falselight", "beacon_flare", &["flares"]),
    ("falselight", "harbour_wave", &["surge"]),
    ("assayer", "assay_weight", &["throw"]),
    ("counterpoise", "counterweight", &["weights"]),
    ("counterpoise", "plumb_fall", &["plumbfall"]),
    ("counterpoise", "pan_wave", &["pan", "tip"]),
    ("pincushion", "pin", &["pins"]),
    ("caretaker", "sheet", &["cover"]),
    ("caretaker", "dust_roll", &["broom"]),
    ("caretaker", "beat_wave", &["beat"]),
    ("caretaker", "mothball", &["shake"]),
    ("fathom", "fathom_slap", &["slap"]),
    ("fathom", "fathom_wave", &["slap"]),
    ("fathom", "fathom_sweep", &["sweep"]),
    ("fathom", "fathom_drum", &["drum"]),
    ("fathom", "fathom_stone", &["flick"]),
];

/// For whoever ran into a foe, or let it run into them.
const TOUCH: &str = "Touching it is enough: keep a step away.";

fn run_into(cause: &str) -> bool {
    matches!(cause, "touch" | "touch:windup")
}

/// The blows `cause` (what `[combat] hurt` calls it: a touch with the attacker's mode, or a shot) can
/// have been, of those `e` has. `busy`: what the foe is at now.
fn blow(e: &Entry, def: Option<&EnemyDef>, cause: &str, busy: &str) -> Option<String> {
    if cause == "touch:attack" {
        return Some(busy.to_owned());
    }
    // (Run into: that was no blow.)
    if run_into(cause) {
        return None;
    }
    let shot = projectile_def(projectile_id(cause)).is_some_and(|p| p.key == cause);
    let mut may: Vec<&str> = (SHOTS.iter().filter(|(k, s, _)| *k == e.key && *s == cause))
        .flat_map(|(_, _, b)| b.iter().copied())
        .collect();
    let mini = def.and_then(|d| d.ai.mini.as_ref());
    let moves = mini.map(|m| m.moves.as_slice()).unwrap_or_default();
    let of_mini = moves.iter().filter(|m| m.proj == cause);
    may.extend(of_mini.map(|m| attack_id(m.pattern).name()));
    if may.is_empty() && shot && e.moves.len() == 1 {
        may.extend(e.moves.keys().map(String::as_str));
    }
    let it = match may.as_slice() {
        [one] => Some(one),
        // (It may have gone on to something else while the shot flew.)
        many => many.iter().find(|m| **m == busy),
    };
    it.map(|b| (*b).to_owned())
}

/// What is said of the blow that felled somebody: the foe (`key`: its kind, `name`), and if its page shows
/// the blow, that and the answer to it. `cause`, `busy`: see [`blow`]. None: nobody was met.
pub fn felled(def: &EnemyDef, cause: &str, busy: &str, book: &Compendium) -> Option<String> {
    let giant = cause.starts_with("fathom_");
    let (_, e) = of(if giant { "fathom" } else { def.counts_as() })?;
    let step = e.step(book);
    if step == Step::Rumour {
        return None;
    }
    let name = if giant { e.name() } else { &def.name };
    // (A boss as its hall remembers it has moves of its own; its page tells of those elsewhere.)
    let itself = giant || def.key == e.key;
    let words = (itself.then(|| blow(e, Some(def), cause, busy)).flatten())
        .and_then(|b| e.moves.get(&b))
        .filter(|w| !w.answer.is_empty())
        .filter(|w| {
            let on_page = scenes(e, step);
            on_page
                .iter()
                .any(|s| s.name == w.name && s.answer == w.answer)
        });
    Some(match words {
        Some(w) => format!("Felled by: {name}, {}. {}", w.name, w.answer),
        // (No secret of its page: that holds for all of them.)
        None if run_into(cause) => format!("Felled by: {name}. {TOUCH}"),
        None => format!("Felled by: {name}"),
    })
}

/// The longest of all these lines (to see that it has room).
pub fn longest() -> Option<String> {
    let lines = super::entries().iter().flat_map(|e| {
        let blows = e.moves.values();
        blows.map(|w| format!("Felled by: {}, {}. {}", e.name(), w.name, w.answer))
    });
    lines.max_by_key(String::len)
}

#[cfg(test)]
mod tests {
    use super::super::entries;
    use super::*;
    use crate::logic::enemy_ai::{AttackId, catalog};

    fn book(kind: &str, wins: u32) -> Compendium {
        let mut c = Compendium::default();
        c.foes_met.insert(kind.to_owned());
        for _ in 0..wins {
            c.add_kill(kind);
        }
        c
    }

    fn say(kind: &str, cause: &str, busy: &str, wins: u32) -> Option<String> {
        felled(
            catalog().by_name(kind).unwrap(),
            cause,
            busy,
            &book(kind, wins),
        )
    }

    #[test]
    fn it_says_what_the_page_shows_and_no_more() {
        let stone = catalog().by_name("stonehorn").unwrap();
        assert_eq!(
            felled(stone, "touch:attack", "charge", &Compendium::default()),
            None
        );
        // The one blow of a foe one has seen is on its page; running into it is none.
        let line = say("stonehorn", "touch:attack", "charge", 0).unwrap();
        assert!(
            line.starts_with("Felled by: Stonehorn, Charge. Stand in front"),
            "{line}"
        );
        assert_eq!(
            say("stonehorn", "touch", "charge", 0).unwrap(),
            "Felled by: Stonehorn. Touching it is enough: keep a step away."
        );
        // Of a boss not beaten yet: the first blow, not the others. After the first win all.
        assert!(
            say("colossus", "shockwave", "volley", 0)
                .unwrap()
                .contains("Jump as they land")
        );
        assert_eq!(
            say("colossus", "orb", "volley", 0).unwrap(),
            "Felled by: Lantern Colossus"
        );
        assert!(
            say("colossus", "orb", "slam", 1)
                .unwrap()
                .contains("Volley.")
        );
        // A shot that two blows throw: the one it is at, else only who it was.
        assert!(say("kilnwraith", "ember_bolt", "perch", 1).unwrap().len() > 30);
        assert_eq!(
            say("kilnwraith", "ember_bolt", "dash", 1).unwrap(),
            "Felled by: Kilnwraith"
        );
    }

    #[test]
    fn the_shots_are_real_and_every_line_is_short_enough() {
        let special = ["beam", "sheet"];
        for (k, shot, blows) in SHOTS {
            let (_, e) = of(k).unwrap();
            let known = special.contains(shot)
                || projectile_def(projectile_id(shot)).is_some_and(|p| p.key == *shot)
                || shot.starts_with("fathom_");
            assert!(known, "{k}: no shot {shot}");
            for b in *blows {
                assert!(e.moves.contains_key(*b), "{k} has no blow {b}");
            }
        }
        let mut told = 0;
        for e in entries() {
            let Some(def) = e.def() else { continue };
            let full = book(&e.key, 60);
            for b in e.moves.keys() {
                let line = felled(def, "touch:attack", b, &full).unwrap();
                told += usize::from(line.contains(". "));
                assert!(line.len() <= 190, "{line}");
            }
            // What a champion throws belongs to one of its blows.
            let moves = def.ai.mini.as_ref().map(|m| m.moves.as_slice());
            for m in (moves.unwrap_or_default().iter()).filter(|m| !m.proj.is_empty()) {
                let b = attack_id(m.pattern);
                assert_ne!(b, AttackId::None);
                let line = felled(def, &m.proj, b.name(), &full).unwrap();
                assert!(line.contains(". "), "{}: {} says {line}", e.key, m.proj);
            }
        }
        assert!(told > 190, "{told} blows have an answer");
    }
}
