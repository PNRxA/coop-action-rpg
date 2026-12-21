//! Text lint over every player-facing string in the data (quests, dialogue, NPCs, items,
//! skills, professions, recipes): unknown `{placeholders}`, leftover TODO / placeholder text,
//! stray whitespace, unbalanced brackets, and lengths that overflow their box at 640x360.

#[cfg(test)]
mod tests {
    use crate::logic::bindings::ACTIONS;
    use crate::logic::quests::quests;

    /// (what, text) of every string the player reads.
    fn strings() -> Vec<(String, String)> {
        let mut out = Vec::new();
        let cat = quests();
        for (id, q) in &cat.quests {
            out.push((format!("quest {id} name"), q.name.clone()));
            out.push((format!("quest {id} summary"), q.summary.clone()));
            for (i, st) in q.steps.iter().enumerate() {
                out.push((format!("quest {id} step {i}"), st.text.clone()));
                for (j, o) in st.objectives.iter().enumerate() {
                    out.push((format!("quest {id} step {i} objective {j}"), o.text.clone()));
                }
            }
        }
        for (id, d) in &cat.dialogues {
            for (i, l) in d.lines.iter().enumerate() {
                out.push((format!("dialogue {id} line {i}"), l.say.clone()));
                for a in &l.alt {
                    out.push((format!("dialogue {id} line {i} alt"), a.say.clone()));
                }
                for c in &l.choices {
                    out.push((format!("dialogue {id} line {i} choice"), c.say.clone()));
                }
            }
        }
        for (id, n) in &cat.npcs {
            out.push((format!("npc {id} name"), n.name.clone()));
            out.push((format!("npc {id} role"), n.role.clone()));
            for b in &n.barks {
                out.push((format!("npc {id} bark"), b.clone()));
            }
        }
        for d in crate::logic::items::ITEM_DB {
            out.push((format!("item {}", d.id), d.name.to_owned()));
        }
        for s in &crate::logic::skills::skills().skills {
            out.push((format!("skill {}", s.id), s.name.clone()));
            out.push((format!("skill {} blurb", s.id), s.blurb.clone()));
            for n in &s.tree {
                out.push((format!("skill {} node {}", s.id, n.id), n.name.clone()));
            }
        }
        let p = crate::logic::prof::data::prof();
        for n in &p.nodes {
            out.push((format!("node {}", n.id), n.name.clone()));
        }
        for r in crate::logic::crafting::recipes() {
            out.push((format!("recipe {}", r.id), r.name()));
        }
        out
    }

    #[test]
    fn player_facing_text_is_clean() {
        let actions: Vec<&str> = ACTIONS.iter().map(|a| a.id).collect();
        let mut bad = Vec::new();
        for (what, t) in strings() {
            if t.trim().is_empty() {
                bad.push(format!("{what}: empty"));
                continue;
            }
            if t != t.trim() || t.contains("  ") {
                bad.push(format!("{what}: stray spaces in {t:?}"));
            }
            let lower = t.to_lowercase();
            for w in [
                "todo",
                "tbd",
                "fixme",
                "xxx",
                "lorem",
                "placeholder",
                "undefined",
                "null",
            ] {
                if lower.split(|c: char| !c.is_alphanumeric()).any(|x| x == w) {
                    bad.push(format!("{what}: '{w}' in {t:?}"));
                }
            }
            for (open, close) in [('(', ')'), ('[', ']'), ('{', '}')] {
                if t.matches(open).count() != t.matches(close).count() {
                    bad.push(format!("{what}: unbalanced {open}{close} in {t:?}"));
                }
            }
            // `{action}` tokens: only in quest objectives, and only real input actions.
            let mut rest = t.as_str();
            while let Some(i) = rest.find('{') {
                let Some(j) = rest[i..].find('}') else { break };
                let name = &rest[i + 1..i + j];
                if !what.contains("objective") {
                    bad.push(format!(
                        "{what}: placeholder {{{name}}} where none is filled in"
                    ));
                } else if !actions.contains(&name) {
                    bad.push(format!("{what}: unknown placeholder {{{name}}}"));
                }
                rest = &rest[i + j + 1..];
            }
        }
        assert!(bad.is_empty(), "text problems:\n{}", bad.join("\n"));
    }

    /// Lengths that fit their box at 640x360 (the boxes wrap, these keep it to their lines).
    #[test]
    fn text_fits_its_box() {
        let limits: [(&str, usize); 8] = [
            ("dialogue", 150), // 3 lines of the dialogue box
            ("choice", 48),    // one choice row
            ("quest", 160),
            ("name", 28),  // quest names: one tracker line
            ("item ", 26), // list rows trim with "...", but names should read whole
            ("skill ", 24),
            ("node ", 24),
            ("recipe ", 30),
        ];
        let mut bad = Vec::new();
        for (what, t) in strings() {
            let n = t.chars().count();
            let lim = if what.ends_with("choice") {
                48
            } else if what.starts_with("quest") && what.ends_with(" name") {
                28
            } else if what.contains("blurb") || what.contains("summary") || what.contains("bark") {
                200
            } else {
                limits
                    .iter()
                    .find(|(k, _)| what.starts_with(k))
                    .map_or(200, |(_, l)| *l)
            };
            if n > lim {
                bad.push(format!("{what}: {n} > {lim} chars: {t:?}"));
            }
        }
        assert!(bad.is_empty(), "too long:\n{}", bad.join("\n"));
    }
}
