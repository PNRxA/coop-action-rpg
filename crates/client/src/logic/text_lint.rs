//! Text lint over every player-facing string in the data (quests, dialogue, NPCs, items,
//! skills, professions, recipes): unknown `{placeholders}`, leftover TODO / placeholder text,
//! stray whitespace, unbalanced brackets, and lengths that overflow their box at 640x360.

#[cfg(test)]
mod tests {
    use crate::logic::bindings::ACTIONS;
    use crate::logic::quests::quests;

    /// A sign that says how to fight somebody stands before the first of them, for whoever comes as the
    /// story brings them: from the neighbour of the lowest level.
    #[test]
    fn advice_comes_before_the_foe() {
        let level = |id: &str| crate::logic::balance::balance().zone_level(id);
        let mut told = 0;
        for z in crate::logic::barriers::world().zones.values() {
            let Some(door) = z.exits.iter().min_by_key(|e| level(&e.target_zone)) else {
                continue;
            };
            let off = |x: f32| (x - door.arrival.x).abs();
            for o in &z.objects {
                let crate::logic::zone::ObjKind::Sign(text) = &o.kind else {
                    continue;
                };
                for kind in &crate::logic::enemy_ai::catalog().kinds {
                    if !text.to_lowercase().contains(&kind.name.to_lowercase()) {
                        continue;
                    }
                    let foes = z.enemy_spawns();
                    let here = foes.iter().filter(|(k, _)| kind.matches(k));
                    let first = here.map(|(_, at)| off(at.x)).min_by(f32::total_cmp);
                    if let Some(first) = first {
                        told += 1;
                        let sign = off(o.feet().x);
                        assert!(
                            sign < first,
                            "{}: {text:?} at {sign}, first at {first}",
                            z.id
                        );
                    }
                }
            }
        }
        assert!(told >= 3, "{told}");
    }

    /// The same for a sign about the ground: in the Cinderworks Gate the one about ledges that give way
    /// stood behind them, and the one about vents behind both.
    #[test]
    fn advice_comes_before_the_hazard() {
        use crate::logic::zone::{ObjKind, Side};
        type Is = fn(&ObjKind) -> bool;
        const SAID: [(&str, Is); 5] = [
            ("vents", |k| matches!(k, ObjKind::Vent { .. })),
            ("slag ledges", |k| matches!(k, ObjKind::Crumble)),
            ("belts", |k| matches!(k, ObjKind::Conveyor { .. })),
            ("pennants", |k| matches!(k, ObjKind::Gust { .. })),
            ("updraft", |k| matches!(k, ObjKind::Updraft { .. })),
        ];
        let level = |id: &str| crate::logic::balance::balance().zone_level(id);
        let (mut told, mut bad) = (0, Vec::new());
        for z in crate::logic::barriers::world().zones.values() {
            let Some(door) = z.exits.iter().min_by_key(|e| level(&e.target_zone)) else {
                continue;
            };
            let along = matches!(door.side, Side::Left | Side::Right);
            let off = |o: &crate::logic::zone::ZoneObject| {
                let d = o.feet() - door.arrival;
                if along { d.x.abs() } else { d.y.abs() }
            };
            for o in &z.objects {
                let ObjKind::Sign(text) = &o.kind else {
                    continue;
                };
                for (_, is) in SAID.iter().filter(|(w, _)| text.to_lowercase().contains(w)) {
                    // (On its floor: up a shaft there are others, later.)
                    let all = (z.objects.iter())
                        .filter(|v| is(&v.kind) && (v.feet().y - o.feet().y).abs() < 96.0);
                    if let Some(first) = all.map(off).min_by(f32::total_cmp) {
                        told += 1;
                        if off(o) > first {
                            bad.push(format!(
                                "{}: {text:?} at {}, first at {first}",
                                z.id,
                                off(o)
                            ));
                        }
                    }
                }
            }
        }
        assert!(told >= 4 && bad.is_empty(), "{told}: {bad:#?}");
    }

    /// Nobody is struck while they still fall into a zone: no foe that is awake notices the place where
    /// they land.
    #[test]
    fn no_foe_waits_where_one_falls_in() {
        use crate::logic::zone::Side;
        let mut bad = Vec::new();
        for z in crate::logic::barriers::world().zones.values() {
            for e in z.exits.iter().filter(|e| e.side == Side::Top) {
                for (k, at) in z.enemy_spawns() {
                    let def = crate::logic::enemy_ai::catalog().by_name(&k).unwrap();
                    let d = at - e.arrival;
                    if d.x.abs() < def.aggro && d.y.abs() < 100.0 {
                        bad.push(format!("{} from {}: {k} {d:?}", z.id, e.target_zone));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// Nobody who travels to a waypoint or gets up at a shrine is noticed at once: no foe that is awake
    /// does from where it stands. (A boss is behind its gate.)
    #[test]
    fn no_foe_waits_at_a_rest_place() {
        use crate::logic::zone::ObjKind;
        let mut bad = Vec::new();
        for z in crate::logic::barriers::world().zones.values() {
            for o in &z.objects {
                if !matches!(o.kind, ObjKind::Waypoint | ObjKind::Shrine) {
                    continue;
                }
                for (k, at) in z.enemy_spawns() {
                    let def = crate::logic::enemy_ai::catalog().by_name(&k).unwrap();
                    let d = at - o.feet();
                    if !def.is_boss() && d.x.abs() < def.aggro && d.y.abs() < 48.0 {
                        bad.push(format!("{} at {:?}: {k} {d:?} {}", z.id, o.cell, def.aggro));
                    }
                }
            }
        }
        assert!(bad.is_empty(), "{bad:#?}");
    }

    /// Nobody is struck in the middle of a talk or a trade: no foe on foot has a level way to somebody, a shop or
    /// another station, nor to a shrine from where it notices one there. The Cinderworks Gate's Anvilback came to
    /// Jory's stall, and a slagworm lived two tiles from Nell.
    #[test]
    fn no_foe_walks_up_to_somebody() {
        use crate::logic::zone::{Cell, ObjKind, TILE};
        let (mut pairs, mut bad) = (0, Vec::new());
        for z in crate::logic::barriers::world().zones.values() {
            let floor = |x, y| z.solid(x, y) || z.cell(x, y) == Cell::OneWay;
            let gates: Vec<(i32, i32)> = (z.objects.iter())
                .filter(|o| matches!(o.kind, ObjKind::Gate(_)))
                .map(|o| ((o.feet().x / TILE) as i32, (o.feet().y / TILE) as i32 - 1))
                .collect();
            for o in &z.objects {
                let all = match o.kind {
                    ObjKind::Npc(_) | ObjKind::Station(_) => true,
                    ObjKind::Shrine | ObjKind::Waypoint => false,
                    _ => continue,
                };
                let (x, y) = ((o.feet().x / TILE) as i32, (o.feet().y / TILE) as i32 - 1);
                for (k, at) in z.enemy_spawns() {
                    let def = crate::logic::enemy_ai::catalog().by_name(&k).unwrap();
                    let (ex, ey) = ((at.x / TILE) as i32, (at.y / TILE) as i32 - 1);
                    let near = all || ((ex - x) as f32 * TILE).abs() < def.aggro;
                    if def.is_boss() || def.flies() || ey != y || !near {
                        continue;
                    }
                    pairs += 1;
                    let mut way = x.min(ex)..=x.max(ex);
                    if way.all(|x| floor(x, y + 1) && !z.solid(x, y) && !gates.contains(&(x, y))) {
                        bad.push(format!("{}: {k} at {ex} to {:?} at {x}", z.id, o.kind));
                    }
                }
            }
        }
        assert!(pairs > 2 && bad.is_empty(), "{pairs}: {bad:#?}");
    }

    /// Where the way goes from one moving platform to the next, the two come near each other often and for
    /// long enough: in the Glimmerdeep Hall a full jump just reached at a moment that came once a minute.
    #[test]
    fn moving_platforms_meet() {
        use crate::logic::zone::{ObjKind, TILE};
        use coop_sim::math::V2;
        const STEP: f64 = 0.05;
        // A full jump rises 51 px and is there after 0.3 s: 50 px at a run, and the feet on the edges.
        let near = |a: V2, b: V2| (a.x - b.x).abs() - 46.0 <= 54.0 && a.y - b.y <= 48.0;
        let (mut pairs, mut bad) = (0, Vec::new());
        for z in crate::logic::barriers::world().zones.values() {
            let moving: Vec<(V2, V2, f64)> = (z.objects.iter())
                .filter_map(|o| match o.kind {
                    ObjKind::Platform { dx, dy, speed } => {
                        let d = V2::new(dx * TILE, dy * TILE);
                        Some((o.feet(), d, f64::from(2.0 * d.length() / speed)))
                    }
                    _ => None,
                })
                .collect();
            let path = |p: &(V2, V2, f64)| {
                let (at, by) = (p.0, p.1);
                (0..=20).map(move |i| at + by * (i as f32 / 20.0))
            };
            for (i, a) in moving.iter().enumerate() {
                for (j, b) in moving.iter().enumerate() {
                    if i == j || !path(a).any(|p| path(b).any(|q| near(p, q))) {
                        continue;
                    }
                    pairs += 1;
                    let at =
                        |p: &(V2, V2, f64), t| coop_sim::terrain::platform_at(p.0, p.1, p.2, t);
                    let (mut since, mut open, mut worst) = (0.0_f64, 0.0_f64, 0.0_f64);
                    for n in 0..6000 {
                        let t = f64::from(n) * STEP;
                        open = if near(at(a, t), at(b, t)) {
                            open + STEP
                        } else {
                            0.0
                        };
                        since = if open >= 0.5 { 0.0 } else { since + STEP };
                        worst = worst.max(since);
                    }
                    if worst >= 10.0 {
                        bad.push(format!("{}: {:?} to {:?}: {worst:.0} s", z.id, a.0, b.0));
                    }
                }
            }
        }
        assert!(pairs > 0 && bad.is_empty(), "{pairs}: {bad:#?}");
    }

    /// Whoever is knocked off a ledge of the Bellows Shaft is caught within a screen: beside the vault's floor one
    /// fell thirty rows, past the shrine.
    #[test]
    fn a_knock_in_the_bellows_shaft_costs_a_screen_at_most() {
        use crate::logic::zone::TILE;
        let z = &crate::logic::barriers::world().zones["bellows_shaft"];
        let floor =
            |x: i32, y: i32| z.solid(x, y) || z.cell(x, y) == crate::logic::zone::Cell::OneWay;
        let (mut worst, mut lanes) = ((0, 0, 0), 0);
        for y in 5..z.height {
            for x in 1..z.width - 1 {
                if !floor(x, y) || floor(x, y - 1) {
                    continue;
                }
                // Off its end, and up to three tiles on.
                for side in [-1, 1] {
                    for off in (1..=3).map(|n| x + n * side) {
                        if (1..=(off - x).abs()).any(|n| floor(x + n * side, y)) {
                            break;
                        }
                        lanes += 1;
                        let below = (y + 1..z.height).find(|y| floor(off, *y));
                        let fall = below.unwrap_or(z.height) - y;
                        worst = worst.max((fall, off, y));
                    }
                }
            }
        }
        let rows = (360.0 / TILE) as i32;
        assert!(lanes > 50 && worst.0 < rows, "{lanes}: {worst:?}");
    }

    /// An updraft ends where the rock begins: it would come out of the floor above.
    #[test]
    fn no_updraft_blows_through_rock() {
        let mut seen = 0;
        for z in crate::logic::barriers::world().zones.values() {
            for o in &z.objects {
                let crate::logic::zone::ObjKind::Updraft { h, .. } = o.kind else {
                    continue;
                };
                seen += 1;
                let (x, y) = o.cell;
                let rock = (y - h as i32 + 1..=y).find(|y| z.solid(x, *y) || z.solid(x + 1, *y));
                assert_eq!(rock, None, "{}: updraft at {x},{y}", z.id);
            }
        }
        assert!(seen > 5, "{seen}");
    }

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
            if *id == "hob" {
                use crate::logic::haul::{FIRST_NOTE, NOTES};
                let all = NOTES.iter().chain([&FIRST_NOTE]);
                out.extend(all.map(|b| ("note bark".to_owned(), (*b).to_owned())));
            }
            for b in &n.barks {
                out.push((format!("npc {id} bark"), b.say.clone()));
            }
        }
        for d in crate::logic::items::ITEM_DB {
            out.push((format!("item {}", d.id), d.name.to_owned()));
        }
        for r in &crate::logic::kit::kit().relics {
            out.push((format!("relic {}", r.id), r.blurb.clone()));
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

    /// "[W] Bo", "[W] the room ledger": a prompt says what the key does, not only what is there.
    #[test]
    fn prompts_say_what_the_key_does() {
        fn walk(dir: &std::path::Path, out: &mut Vec<String>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    walk(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(std::fs::read_to_string(p).unwrap());
                }
            }
        }
        let mut code = Vec::new();
        let nodes = concat!(env!("CARGO_MANIFEST_DIR"), "/src/nodes");
        walk(std::path::Path::new(nodes), &mut code);
        let mut seen = 0;
        for text in code.iter().flat_map(|c| c.split("\"Up: ").skip(1)) {
            let text = text.split('"').next().unwrap();
            // (`{} the {}`: the verb of the profession comes first.)
            let first = text.split(' ').next().unwrap();
            let verb = first.starts_with(|c: char| c.is_ascii_lowercase()) || text != first;
            let thing = ["the", "a", "an", "your", "waypoint"].contains(&first);
            let name = first.starts_with(|c: char| c.is_ascii_uppercase());
            assert!(verb && !thing && !name, "[W] {text}");
            seen += 1;
        }
        assert!(seen > 30, "{seen}");
    }

    /// "(recharges in value seconds)" stood above the line that says how many.
    #[test]
    fn no_notes_to_the_programmer() {
        for (what, t) in strings()
            .into_iter()
            .filter(|(w, _)| w.starts_with("relic"))
        {
            let note = ["(value)", "in value", "(tenths", "(%"];
            assert!(!note.iter().any(|n| t.contains(n)), "{what}: {t:?}");
        }
    }

    /// The tracker says "(optional)" itself, and it was there twice.
    #[test]
    fn optional_steps_say_so_once() {
        for (what, t) in strings() {
            assert!(!t.contains("(optional)"), "{what}: {t:?}");
        }
    }

    /// Mott was said to wait by the west wall of Lanternrest and stood beside Wick.
    #[test]
    fn nobody_waits_by_a_wall_they_are_far_from() {
        let text = include_str!("../../../../godot/levels/hub.zone");
        let hub = crate::logic::zone::ZoneDef::parse(text).unwrap();
        for (what, t) in strings() {
            if !t.contains("west wall") {
                continue;
            }
            for (id, n) in quests().npcs.iter().filter(|(_, n)| t.contains(&n.name)) {
                let at = (hub.objects.iter())
                    .find(|o| matches!(&o.kind, crate::logic::zone::ObjKind::Npc(x) if x == id));
                assert!(
                    at.is_none_or(|o| o.cell.0 < 12),
                    "{what}: {} isn't there",
                    n.name
                );
            }
        }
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
