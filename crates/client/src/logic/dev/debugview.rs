//! What the debug view shows, engine-free: its layers, what it says about an enemy, the reach
//! check of a zone, tile runs and label placement. Drawn by `nodes/game/dev/debug_view.rs`.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use crate::logic::enemy_ai::{AttackId, EnemyBrain, Mode};
use crate::logic::math::{Rect, V2};
use crate::logic::movement::MoveParams;
use crate::logic::reach::{Spot, Target, ZoneGraph, targets};
use crate::logic::zone::{Cell, ObjKind, TILE, ZoneDef, ZoneObject, cell_feet};

/// The layers of `view`: (id, what it shows).
pub const LAYERS: [(&str, &str); 9] = [
    ("hitboxes", "Attacks, contact boxes, projectiles"),
    ("hurtboxes", "Where players and enemies can be hit"),
    ("tiles", "Collision: rock, one-way, hazards, gates"),
    ("ai", "Enemy states, timers, HP, targets"),
    ("net", "Unanswered hits, ping, traffic"),
    ("reach", "Where a new character can get to"),
    ("scene", "Lights, nodes, draw calls"),
    ("exits", "Exits and entry points"),
    ("props", "Names and ids of things to use"),
];

/// Layers that are on, as bits in the order of [`LAYERS`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Layers(pub u16);

impl Layers {
    pub const ALL: Layers = Layers((1 << LAYERS.len()) - 1);

    fn bit(id: &str) -> u16 {
        LAYERS.iter().position(|l| l.0 == id).map_or(0, |i| 1 << i)
    }
    pub fn has(self, id: &str) -> bool {
        self.0 & Self::bit(id) != 0
    }
    pub fn any(self) -> bool {
        self.0 != 0
    }
    pub fn set(&mut self, id: &str, on: bool) {
        let b = if id == "all" {
            Self::ALL.0
        } else {
            Self::bit(id)
        };
        self.0 = if on { self.0 | b } else { self.0 & !b };
    }
    pub fn names(self) -> impl Iterator<Item = &'static str> {
        LAYERS.iter().map(|l| l.0).filter(move |id| self.has(id))
    }
}

/// The `ai` layer's lines about an enemy.
pub fn enemy_lines(id: u32, b: &EnemyBrain) -> [String; 2] {
    let mut head = format!("#{id} {} L{}", b.def.key, b.level);
    if b.elite.is_elite() {
        head.push_str(&format!(" {:?}", b.elite).to_lowercase());
    }
    if b.def.is_boss() {
        head.push_str(&format!(" P{} stagger {}", b.phase, b.meter));
    }
    let mut state = format!("{:?}", b.mode).to_lowercase();
    if b.n != AttackId::None && matches!(b.mode, Mode::Windup | Mode::Attack | Mode::Recover) {
        state.push_str(&format!(" {}", b.n.name()));
    }
    if b.t > 0.0 && b.t.is_finite() {
        state.push_str(&format!(" {:.1}s", b.t));
    }
    if b.cd > 0.0 && b.cd.is_finite() {
        state.push_str(&format!(" cd {:.1}", b.cd));
    }
    state.push_str(&format!(" {}/{}", b.hp.max(0), b.max_hp));
    [head, state]
}

/// What a fallen enemy waits for before it comes back.
pub fn return_line(b: &EnemyBrain) -> String {
    let t = b.respawn_in();
    if b.rest_pending() {
        "rested: back once out of sight".into()
    } else if t.is_finite() {
        format!("back in {t:.0} s")
    } else {
        "down until a rest".into()
    }
}

/// The point an attack is locked on, while it is.
pub fn enemy_target(b: &EnemyBrain) -> Option<V2> {
    (matches!(b.mode, Mode::Windup | Mode::Attack) && b.aim != V2::ZERO).then_some(b.aim)
}

/// Collision cells inside the view, merged into runs along each row: (box, one-way).
pub fn tile_runs(z: &ZoneDef, view: Rect, out: &mut Vec<(Rect, bool)>) {
    out.clear();
    let cell = |v: f32| (v / TILE).floor() as i32;
    let (x0, x1) = (cell(view.pos.x).max(0), cell(view.pos.x + view.size.x));
    let (y0, y1) = (cell(view.pos.y).max(0), cell(view.pos.y + view.size.y));
    let x1 = x1.min(z.width - 1);
    for y in y0..=y1.min(z.height - 1) {
        let mut x = x0;
        while x <= x1 {
            let c = z.cell(x, y);
            let start = x;
            while x <= x1 && z.cell(x, y) == c {
                x += 1;
            }
            if c != Cell::Air {
                let (px, py) = (start as f32 * TILE, y as f32 * TILE);
                let w = (x - start) as f32 * TILE;
                let h = if c == Cell::OneWay { 3.0 } else { TILE };
                out.push((Rect::new(px, py, w, h), c == Cell::OneWay));
            }
        }
    }
}

/// The `props` layer's name for an object: its id without the zone, or what the game calls it
/// (NPCs, resource nodes, stations). `None`: nothing to use (decoration, hazards, spawners).
pub fn prop_name(o: &ZoneObject) -> Option<String> {
    let id = o.id.rsplit('/').next().unwrap_or(&o.id);
    Some(match &o.kind {
        ObjKind::Npc(n) => format!("npc {n}"),
        ObjKind::Node { kind, .. } => format!("{id} {kind}"),
        ObjKind::Craft(k) => format!("{id} {k}"),
        ObjKind::Station(s) => format!("{id} {}", s.id()),
        ObjKind::Lodge(l) => format!("{id} {}", l.tag()),
        ObjKind::Spawn
        | ObjKind::Enemy(_)
        | ObjKind::Spikes { .. }
        | ObjKind::Platform { .. }
        | ObjKind::Deco(_)
        | ObjKind::Prop(_)
        | ObjKind::Vent { .. }
        | ObjKind::Crumble
        | ObjKind::Dust
        | ObjKind::Shaft { .. }
        | ObjKind::Conveyor { .. }
        | ObjKind::Hidden
        | ObjKind::Gust { .. }
        | ObjKind::Updraft { .. } => return None,
        _ => id.to_owned(),
    })
}

/// Where a label wanting to be at `want` goes so it covers none of `placed`: there, or higher,
/// one row at a time. `None` when a few rows up is still taken (it is left out).
pub fn settle(placed: &[Rect], want: Rect) -> Option<Rect> {
    let mut r = want;
    for _ in 0..7 {
        match placed.iter().find(|p| p.intersects(&r)) {
            None => return Some(r),
            Some(p) => r.pos.y = p.pos.y - r.size.y - 1.0,
        }
    }
    None
}

/// A zone checked with `logic/reach.rs`: a character without unlocks, from every way in.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ReachView {
    pub zone: String,
    pub spots: std::collections::BTreeSet<Spot>,
    /// Exits and objects out of reach: (name, feet).
    pub missing: Vec<(String, V2)>,
    pub checked: usize,
    pub secs: f32,
}

impl ReachView {
    /// Works it out (up to seconds; on a thread). `None`: `stop` was set.
    pub fn compute(z: &ZoneDef, stop: &AtomicBool) -> Option<Self> {
        let t0 = Instant::now();
        let mut entries = vec![z.spawn];
        entries.extend(z.exits.iter().map(|e| e.arrival));
        let r = ZoneGraph::new(z, MoveParams::default())
            .explore_while(&entries, || !stop.load(Ordering::Relaxed))?;
        let all = targets(z);
        let checked = all.len();
        let missing = all
            .into_iter()
            .filter(|(_, t)| !r.reaches(t))
            .map(|(name, t)| {
                let (x, y) = match &t {
                    Target::Cells(c, _) => c.first().copied().unwrap_or_default(),
                    Target::Stand(c) => *c,
                };
                (name, cell_feet(x, y))
            })
            .collect();
        Some(Self {
            zone: z.id.clone(),
            spots: r.spots,
            missing,
            checked,
            secs: t0.elapsed().as_secs_f32(),
        })
    }

    pub fn summary(&self) -> Vec<String> {
        let mut v = vec![format!(
            "reach of {}: {} spots, {} of {} exits and objects in reach ({:.1} s)",
            self.zone,
            self.spots.len(),
            self.checked - self.missing.len(),
            self.checked,
            self.secs
        )];
        v.extend(
            self.missing
                .iter()
                .map(|m| format!("  out of reach: {}", m.0)),
        );
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::enemy_ai::{enemy_def, kind_id};

    fn zone(grid: &str) -> ZoneDef {
        ZoneDef::parse(&format!("zone t\nbiome ruins\nmap 0 0\ngrid\n{grid}end\n")).unwrap()
    }

    #[test]
    fn layers_switch_one_by_one_and_all_together() {
        let mut l = Layers::default();
        l.set("ai", true);
        l.set("tiles", true);
        assert_eq!(l.names().collect::<Vec<_>>(), ["tiles", "ai"]);
        l.set("ai", false);
        assert!(l.has("tiles") && !l.has("ai"));
        l.set("all", true);
        assert_eq!(l, Layers::ALL);
        assert_eq!(l.names().count(), LAYERS.len());
        l.set("all", false);
        assert!(!l.any());
        l.set("nonsense", true);
        assert!(!l.any());
    }

    #[test]
    fn enemies_say_what_they_do() {
        let mut b = EnemyBrain::new(enemy_def(kind_id("shellgrub").unwrap()), V2::ZERO, 5);
        b.mode = Mode::Windup;
        b.n = AttackId::Lunge;
        b.t = 0.42;
        b.aim = V2::new(3.0, 4.0);
        let [head, state] = enemy_lines(7, &b);
        assert_eq!(head, "#7 shellgrub L5");
        assert!(state.starts_with("windup lunge 0.4s"), "{state}");
        assert!(state.ends_with(&format!("{0}/{0}", b.max_hp)), "{state}");
        assert_eq!(enemy_target(&b), Some(V2::new(3.0, 4.0)));
        b.mode = Mode::Idle;
        assert_eq!(enemy_target(&b), None);
    }

    #[test]
    fn tile_runs_are_merged_and_cut_to_the_view() {
        let z = zone("######\n#....#\n#P...#\n##==##\n");
        let mut out = Vec::new();
        tile_runs(&z, Rect::new(-50.0, -50.0, 500.0, 500.0), &mut out);
        assert_eq!(out.len(), 1 + 2 + 2 + 3);
        assert_eq!(out[6], (Rect::new(32.0, 48.0, 32.0, 3.0), true));
        tile_runs(&z, Rect::new(17.0, 17.0, 10.0, 10.0), &mut out);
        assert!(out.is_empty(), "{out:?}");
        // A view outside the map is fine.
        tile_runs(&z, Rect::new(900.0, 900.0, 10.0, 10.0), &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn things_to_use_have_names_and_scenery_has_none() {
        let z = zone("######\n#....#\n#PC^o#\n######\n");
        let names: Vec<String> = z.objects.iter().filter_map(prop_name).collect();
        assert!(names.iter().any(|n| n.starts_with("chest")), "{names:?}");
        assert!(
            !names
                .iter()
                .any(|n| n.contains("spike") || n.contains("spawn")),
            "{names:?}"
        );
    }

    #[test]
    fn labels_climb_over_each_other() {
        let want = Rect::new(0.0, 100.0, 50.0, 8.0);
        let mut placed = Vec::new();
        while let Some(r) = settle(&placed, want) {
            assert!(!placed.iter().any(|p: &Rect| p.intersects(&r)));
            placed.push(r);
        }
        assert_eq!(placed.len(), 7);
        assert_eq!(placed[1].pos.y, 91.0);
    }

    #[test]
    fn the_reach_check_finds_what_is_walled_in_and_can_be_stopped() {
        let z = zone(
            "############\n#......#...#\n#......#...#\n#......#...#\n#P..C..#.C.#\n############\n",
        );
        let go = AtomicBool::new(false);
        let r = ReachView::compute(&z, &go).unwrap();
        assert_eq!(r.checked, 2);
        assert_eq!(r.missing.len(), 1);
        assert!(r.missing[0].1.x > 8.0 * TILE);
        assert!(r.spots.contains(&(4, 4)) && !r.spots.contains(&(8, 4)));
        let s = r.summary();
        assert!(s[0].contains("1 of 2") && s[1].contains("chest"), "{s:?}");
        go.store(true, Ordering::Relaxed);
        assert_eq!(ReachView::compute(&z, &go), None);
    }
}
