//! What can be bumped into in one zone, as it stands now: rock and ledges looked up by cell, closed
//! gates, belts, moving platforms, crumbling ledges. The same bodies as on the engine's world layer
//! (`nodes/zone_view.rs`, `nodes/props.rs`), without the engine; [`super::body`] slides boxes
//! through it.

use super::math::{Rect, V2};
use super::zone::{Cell, GateTrigger, ObjKind, TILE, ZoneDef};

/// Rock this many cells deep outside the map collides too (`zone_view.rs` builds no more either).
pub const RIM: i32 = 2;
/// How thick a one-way ledge is (`oneway_rect` of every tile set).
pub const LEDGE: f32 = 6.0;
/// The engine joins tiles only within squares of this many cells.
const JOINED: i32 = 16;

/// Boxes of the props, from their feet (`assets/props/props.json`: `collision` less `anchor`).
pub const GATE: Rect = Rect::new(-11.0, -42.0, 22.0, 42.0);
pub const PLATFORM: Rect = Rect::new(-23.0, 0.0, 46.0, 6.0);
pub const CRUMBLE: Rect = Rect::new(-8.0, 0.0, 16.0, 6.0);
pub const BELT: Rect = Rect::new(-8.0, -7.0, 16.0, 8.0);

/// A crumbling ledge: how long it shakes, is gone and takes to come back.
pub const CRUMBLE_SHAKE: f32 = 0.5;
pub const CRUMBLE_GONE: f32 = 3.5;
pub const CRUMBLE_REFORM: f32 = 0.4;

/// Crumbling ledge life cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrumbleStage {
    Solid,
    /// Shaking (the warning), about to give way. It still holds.
    Shaking,
    Gone,
    Reforming,
}

/// Where a platform that leaves `start` for `start + delta` and comes back within `period` seconds
/// is at `clock`. (Eased at the ends. Its body stands on whole pixels.)
pub fn platform_at(start: V2, delta: V2, period: f64, clock: f64) -> V2 {
    let phase = (clock % period) / period;
    let tri = if phase < 0.5 {
        phase * 2.0
    } else {
        2.0 - phase * 2.0
    };
    let eased = (tri * tri * (3.0 - 2.0 * tri)) as f32;
    V2::new(start.x + delta.x * eased, start.y + delta.y * eased)
}

/// Something a box can touch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Part {
    /// Whether a box touches it is asked of this.
    pub lo: V2,
    pub hi: V2,
    /// Whoever is in it gets out at these: of rock, the ends of the row and of the column of rock
    /// through the cell. So nobody is caught at the seam between two cells.
    pub out_lo: V2,
    pub out_hi: V2,
    /// Holds only from above.
    pub one_way: bool,
    /// How far it came up in the last step (one-way ones catch that much deeper).
    pub risen: f32,
    /// How fast it carries what stands on it.
    pub vel: V2,
    /// Which one it is, and among the props' bodies.
    pub id: u32,
    pub block: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Tile {
    /// Rock: cells to the end of the rock, itself counted, left, up, right and down (0: no rock).
    run: [u16; 4],
    /// Ledge: its number + 1.
    ledge: u16,
    /// The bodies of props in this cell: where in `Terrain::listed`, and how many.
    first: u16,
    count: u16,
}

#[derive(Debug, Clone, PartialEq)]
enum Kind {
    Gate,
    Belt,
    Crumble { stage: CrumbleStage, t: f32 },
    Platform { start: V2, delta: V2, period: f64 },
}

/// The body of a prop.
#[derive(Debug, Clone, PartialEq)]
struct Block {
    id: String,
    feet: V2,
    area: Rect,
    solid: bool,
    vel: V2,
    risen: f32,
    kind: Kind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Terrain {
    /// With the rim.
    cols: i32,
    rows: i32,
    tiles: Vec<Tile>,
    ledges: Vec<Rect>,
    /// Platforms first.
    blocks: Vec<Block>,
    platforms: usize,
    listed: Vec<u16>,
    shut: Vec<Rect>,
    /// `tick` ran: a platform's way since is its speed.
    ticked: bool,
}

fn cell_of(px: f32) -> i32 {
    (px / TILE).floor() as i32
}

impl Terrain {
    /// As it is when somebody comes in: gates shut (a boss's open), ledges whole.
    pub fn new(z: &ZoneDef) -> Self {
        let mut blocks: Vec<Block> = z
            .objects
            .iter()
            .filter_map(|o| {
                let mut feet = o.feet();
                let (shape, solid, vel, kind) = match &o.kind {
                    ObjKind::Gate(t) => (GATE, *t != GateTrigger::Boss, 0.0, Kind::Gate),
                    ObjKind::Conveyor { speed } => (BELT, true, *speed, Kind::Belt),
                    ObjKind::Crumble => {
                        // (It is the top of its cell.)
                        feet.y -= TILE;
                        let (stage, t) = (CrumbleStage::Solid, 0.0);
                        (CRUMBLE, true, 0.0, Kind::Crumble { stage, t })
                    }
                    ObjKind::Platform { dx, dy, speed } => {
                        let delta = V2::new(dx * TILE, dy * TILE);
                        let period = f64::from(2.0 * delta.length().max(1.0) / speed.max(1.0));
                        let start = feet;
                        (
                            PLATFORM,
                            true,
                            0.0,
                            Kind::Platform {
                                start,
                                delta,
                                period,
                            },
                        )
                    }
                    _ => return None,
                };
                Some(Block {
                    id: o.id.clone(),
                    feet,
                    area: at(shape, feet),
                    solid,
                    vel: V2::new(vel, 0.0),
                    risen: 0.0,
                    kind,
                })
            })
            .collect();
        let moves = |b: &Block| matches!(b.kind, Kind::Platform { .. });
        blocks.sort_by_key(|b| !moves(b));
        let platforms = blocks.iter().filter(|b| moves(b)).count();
        let mut t = Self {
            cols: z.width + 2 * RIM,
            rows: z.height + 2 * RIM,
            tiles: Vec::new(),
            ledges: Vec::new(),
            blocks,
            platforms,
            listed: Vec::new(),
            shut: Vec::new(),
            ticked: false,
        };
        t.tiles = vec![Tile::default(); (t.cols * t.rows) as usize];
        t.lay(z);
        t.list();
        t.shut_gates();
        t
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let (c, r) = (x + RIM, y + RIM);
        (c >= 0 && r >= 0 && c < self.cols && r < self.rows).then(|| (r * self.cols + c) as usize)
    }

    /// Rock and ledges.
    fn lay(&mut self, z: &ZoneDef) {
        let cell = |x: i32, y: i32| {
            let rim = x < -RIM || y < -RIM || x >= z.width + RIM || y >= z.height + RIM;
            if rim || z.hidden(x, y) {
                Cell::Air
            } else {
                z.view_cell(x, y)
            }
        };
        let (xs, ys) = (-RIM..z.width + RIM, -RIM..z.height + RIM);
        for y in ys.clone() {
            for x in xs.clone() {
                match cell(x, y) {
                    Cell::Solid => {
                        // (Left and up; right and down on the way back.)
                        let run = |i: usize, dx: i32, dy: i32| {
                            let n = self.index(x - dx, y - dy);
                            1 + n.map_or(0, |n| self.tiles[n].run[i])
                        };
                        let (l, u) = (run(0, 1, 0), run(1, 0, 1));
                        if let Some(i) = self.index(x, y) {
                            self.tiles[i].run = [l, u, 0, 0];
                        }
                    }
                    Cell::OneWay => {
                        let joined = x.rem_euclid(JOINED) != 0 && cell(x - 1, y) == Cell::OneWay;
                        match self.ledges.last_mut().filter(|_| joined) {
                            Some(l) => l.size.x += TILE,
                            None => {
                                let (x, y) = (x as f32 * TILE, y as f32 * TILE);
                                self.ledges.push(Rect::new(x, y, TILE, LEDGE));
                            }
                        }
                        if let Some(i) = self.index(x, y) {
                            self.tiles[i].ledge = self.ledges.len() as u16;
                        }
                    }
                    Cell::Air => {}
                }
            }
        }
        for y in ys.rev() {
            for x in xs.clone().rev() {
                let Some(i) = self.index(x, y).filter(|i| self.tiles[*i].run[0] > 0) else {
                    continue;
                };
                let run = |i: usize, dx: i32, dy: i32| {
                    let n = self.index(x + dx, y + dy);
                    1 + n.map_or(0, |n| self.tiles[n].run[i])
                };
                let (r, d) = (run(2, 1, 0), run(3, 0, 1));
                self.tiles[i].run[2] = r;
                self.tiles[i].run[3] = d;
            }
        }
    }

    /// Which bodies of props that stay where they are lie in which cell.
    fn list(&mut self) {
        let mut all = Vec::new();
        for (n, b) in self.blocks.iter().enumerate().skip(self.platforms) {
            let (lo, hi) = span(&b.area);
            for y in lo.1..=hi.1 {
                all.extend((lo.0..=hi.0).filter_map(|x| Some((self.index(x, y)?, n as u16))));
            }
        }
        all.sort_unstable();
        for (at, (cell, n)) in all.into_iter().enumerate() {
            let t = &mut self.tiles[cell];
            if t.count == 0 {
                t.first = at as u16;
            }
            t.count += 1;
            self.listed.push(n);
        }
    }

    fn shut_gates(&mut self) {
        self.shut.clear();
        for b in &self.blocks {
            if matches!(b.kind, Kind::Gate) && b.solid {
                let (x, y) = (cell_of(b.feet.x), cell_of(b.feet.y - 0.5));
                self.shut.extend((0..3).map(|d| {
                    let (x, y) = (x as f32 * TILE, (y - d) as f32 * TILE);
                    Rect::new(x, y, TILE, TILE)
                }));
            }
        }
    }

    /// Closes or opens the gate called `id`. True if that changed anything.
    pub fn set_gate(&mut self, id: &str, closed: bool) -> bool {
        let gate = |b: &&mut Block| b.id == id && matches!(b.kind, Kind::Gate);
        let Some(b) = self.blocks.iter_mut().find(gate) else {
            return false;
        };
        let changed = b.solid != closed;
        b.solid = closed;
        self.shut_gates();
        changed
    }

    /// Somebody stepped on the crumbling ledge called `id`. True if it starts to shake.
    pub fn trigger_hazard(&mut self, id: &str) -> bool {
        for b in self.blocks.iter_mut().filter(|b| b.id == id) {
            if let Kind::Crumble { stage, t } = &mut b.kind
                && *stage == CrumbleStage::Solid
            {
                (*stage, *t) = (CrumbleStage::Shaking, CRUMBLE_SHAKE);
                return true;
            }
        }
        false
    }

    /// How a crumbling ledge stands.
    pub fn hazard(&self, id: &str) -> Option<CrumbleStage> {
        self.blocks.iter().find_map(|b| match b.kind {
            Kind::Crumble { stage, .. } if b.id == id => Some(stage),
            _ => None,
        })
    }

    /// One step of `dt`: platforms go where they are at `clock` (seconds, the same for everybody).
    pub fn tick(&mut self, dt: f32, clock: f64) {
        let known = std::mem::replace(&mut self.ticked, true);
        for b in &mut self.blocks {
            match &mut b.kind {
                Kind::Gate | Kind::Belt => {}
                Kind::Platform {
                    start,
                    delta,
                    period,
                } => {
                    let to = platform_at(*start, *delta, *period, clock);
                    let to = V2::new(to.x.round(), to.y.round());
                    let way = if known { to - b.feet } else { V2::ZERO };
                    b.feet = to;
                    b.area = at(PLATFORM, to);
                    b.vel = V2::new(way.x / dt, way.y / dt);
                    b.risen = (-way.y).max(0.0);
                }
                Kind::Crumble { stage, t } => {
                    if *stage == CrumbleStage::Solid {
                        continue;
                    }
                    *t -= dt;
                    if *t > 0.0 {
                        continue;
                    }
                    (*stage, *t) = match stage {
                        CrumbleStage::Shaking => (CrumbleStage::Gone, CRUMBLE_GONE),
                        CrumbleStage::Gone => (CrumbleStage::Reforming, CRUMBLE_REFORM),
                        _ => (CrumbleStage::Solid, 0.0),
                    };
                    b.solid = *stage == CrumbleStage::Solid;
                }
            }
        }
    }

    /// Closed gates as the cells they stand in: what brains and shots take for a wall. (The body of
    /// one is a little wider, [`GATE`].)
    pub fn closed_gate_rects(&self) -> &[Rect] {
        &self.shut
    }

    /// The bodies of props that are solid from all sides: closed gates and belts.
    pub fn walls(&self) -> impl Iterator<Item = &Rect> {
        let solid = |b: &&Block| b.solid && matches!(b.kind, Kind::Gate | Kind::Belt);
        self.blocks.iter().filter(solid).map(|b| &b.area)
    }

    /// Every moving platform as it stands now, and its speed.
    pub fn platforms(&self) -> impl Iterator<Item = (&str, Rect, V2)> {
        let moving = &self.blocks[..self.platforms];
        moving.iter().map(|b| (b.id.as_str(), b.area, b.vel))
    }

    /// How fast the prop's body `block` carries what stands on it.
    pub fn carries(&self, block: u16) -> V2 {
        self.blocks
            .get(usize::from(block))
            .map_or(V2::ZERO, |b| b.vel)
    }

    fn part(&self, n: usize) -> Part {
        let b = &self.blocks[n];
        let (lo, hi) = (b.area.pos, b.area.pos + b.area.size);
        Part {
            lo,
            hi,
            out_lo: lo,
            out_hi: hi,
            one_way: matches!(b.kind, Kind::Platform { .. } | Kind::Crumble { .. }),
            risen: b.risen,
            vel: b.vel,
            id: (1 << 30) | n as u32,
            block: Some(n as u16),
        }
    }

    /// Shows `f` everything that may touch the box from `lo` to `hi`, each once.
    pub fn near(&self, lo: V2, hi: V2, mut f: impl FnMut(&Part)) {
        // (Touching counts.)
        const SLACK: f32 = 0.01;
        let (x0, y0) = (cell_of(lo.x - SLACK), cell_of(lo.y - SLACK));
        let (x1, y1) = (cell_of(hi.x + SLACK), cell_of(hi.y + SLACK));
        let (x0, y0) = (x0.max(-RIM), y0.max(-RIM));
        let (x1, y1) = (x1.min(self.cols - RIM - 1), y1.min(self.rows - RIM - 1));
        // (From below and from the right, as the engine mostly does: who fits a passage to the pixel is
        // pushed by one side after the other, and has the floor under it in the end.)
        for y in (y0..=y1).rev() {
            for x in (x0..=x1).rev() {
                let i = ((y + RIM) * self.cols + x + RIM) as usize;
                let t = &self.tiles[i];
                let corner = V2::new(x as f32 * TILE, y as f32 * TILE);
                if t.run[0] > 0 {
                    let run = t.run.map(|n| f32::from(n) * TILE);
                    f(&Part {
                        lo: corner,
                        hi: corner + V2::new(TILE, TILE),
                        out_lo: corner + V2::new(TILE - run[0], TILE - run[1]),
                        out_hi: corner + V2::new(run[2], run[3]),
                        one_way: false,
                        risen: 0.0,
                        vel: V2::ZERO,
                        id: i as u32,
                        block: None,
                    });
                }
                if t.ledge > 0 {
                    let l = &self.ledges[usize::from(t.ledge) - 1];
                    if x == cell_of(l.pos.x).max(x0) {
                        let hi = l.pos + l.size;
                        f(&Part {
                            lo: l.pos,
                            hi,
                            out_lo: l.pos,
                            out_hi: hi,
                            one_way: true,
                            risen: 0.0,
                            vel: V2::ZERO,
                            id: (1 << 29) | u32::from(t.ledge),
                            block: None,
                        });
                    }
                }
                let first = usize::from(t.first);
                for n in &self.listed[first..first + usize::from(t.count)] {
                    let n = usize::from(*n);
                    let b = &self.blocks[n];
                    let (from, _) = span(&b.area);
                    if b.solid && (x, y) == (from.0.max(x0), from.1.max(y0)) {
                        f(&self.part(n));
                    }
                }
            }
        }
        for n in 0..self.platforms {
            let a = &self.blocks[n].area;
            if a.pos.x <= hi.x + SLACK
                && a.pos.x + a.size.x >= lo.x - SLACK
                && a.pos.y <= hi.y + SLACK
                && a.pos.y + a.size.y >= lo.y - SLACK
            {
                f(&self.part(n));
            }
        }
    }
}

/// The box of a prop that stands at `feet`.
fn at(shape: Rect, feet: V2) -> Rect {
    Rect {
        pos: feet + shape.pos,
        size: shape.size,
    }
}

/// First and last cell a rectangle lies in.
fn span(r: &Rect) -> ((i32, i32), (i32, i32)) {
    let end = r.pos + r.size - V2::new(0.01, 0.01);
    (
        (cell_of(r.pos.x), cell_of(r.pos.y)),
        (cell_of(end.x), cell_of(end.y)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn zone(legend: &str, grid: &str) -> ZoneDef {
        ZoneDef::parse(&format!(
            "{legend}zone t\nbiome ruins\nmap 0 0\ngrid\n{grid}end\n"
        ))
        .unwrap()
    }

    fn near(t: &Terrain, x: f32, y: f32, w: f32, h: f32) -> Vec<Part> {
        let mut all = Vec::new();
        t.near(V2::new(x, y), V2::new(x + w, y + h), |p| all.push(*p));
        all
    }

    fn assets(path: &str) -> serde_json::Value {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/assets");
        serde_json::from_str(&std::fs::read_to_string(dir.join(path)).unwrap()).unwrap()
    }

    #[test]
    fn rock_and_ledges_by_cell() {
        // A ledge from cell 14 to 18: the engine joins tiles up to 16 and from there.
        let row = |s: &str| format!("#{s:.<20}#\n");
        let grid = format!(
            "{}{}{}{}",
            "#".repeat(22) + "\n",
            row("P"),
            row(".............====="),
            "#".repeat(22) + "\n"
        );
        let t = Terrain::new(&zone("", &grid));
        assert!(near(&t, 40.0, 20.0, 4.0, 4.0).is_empty(), "air");
        // The floor's cells know how far the rock goes: to the rim beside and below the map.
        let floor = near(&t, 40.0, 50.0, 4.0, 4.0);
        assert_eq!(floor.len(), 1);
        let p = floor[0];
        assert_eq!((p.lo, p.hi), (V2::new(32.0, 48.0), V2::new(48.0, 64.0)));
        assert_eq!(p.out_lo, V2::new(-32.0, 48.0));
        assert_eq!(p.out_hi, V2::new(24.0 * TILE, 96.0));
        assert!(!p.one_way && p.block.is_none());
        let ledges = near(&t, 230.0, 30.0, 60.0, 6.0);
        let mut areas: Vec<(f32, f32, f32)> = ledges
            .iter()
            .inspect(|p| assert!(p.one_way))
            .map(|p| (p.lo.x, p.hi.x, p.hi.y - p.lo.y))
            .collect();
        areas.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(areas, [(224.0, 256.0, LEDGE), (256.0, 304.0, LEDGE)]);
        // Two cells of rim, then nothing.
        assert_eq!(near(&t, -30.0, 20.0, 1.0, 1.0).len(), 1);
        assert!(near(&t, -40.0, 20.0, 1.0, 1.0).is_empty());
        assert!(near(&t, 1e9, -1e9, 10.0, 10.0).is_empty());
    }

    #[test]
    fn gates_shut_and_open() {
        let z = zone(
            "legend G gate clear\nlegend B gate boss\n",
            "##########\n#........#\n#........#\n#P.G...B.#\n##########\n",
        );
        let mut t = Terrain::new(&z);
        let ids: Vec<&str> = (z.objects.iter())
            .filter(|o| matches!(o.kind, ObjKind::Gate(_)))
            .map(|o| o.id.as_str())
            .collect();
        // A boss's is open until the fight.
        let cells = |x: f32| [48.0, 32.0, 16.0].map(|y| Rect::new(x, y, TILE, TILE));
        assert_eq!(t.closed_gate_rects(), cells(48.0));
        assert_eq!(near(&t, 50.0, 40.0, 2.0, 2.0).len(), 1);
        assert!(near(&t, 118.0, 40.0, 2.0, 2.0).is_empty());
        assert!(t.set_gate(ids[1], true) && !t.set_gate(ids[1], true));
        assert_eq!(t.closed_gate_rects(), [cells(48.0), cells(112.0)].concat());
        let p = near(&t, 118.0, 40.0, 2.0, 2.0)[0];
        assert_eq!((p.lo, p.hi), (V2::new(109.0, 22.0), V2::new(131.0, 64.0)));
        assert!(!p.one_way && p.block.is_some());
        assert!(t.set_gate(ids[0], false) && t.set_gate(ids[1], false));
        assert!(t.closed_gate_rects().is_empty());
        assert!(!t.set_gate("t/nothing", true));
    }

    #[test]
    fn a_crumbling_ledge_shakes_goes_and_comes_back() {
        const DT: f32 = 1.0 / 60.0;
        let z = zone(
            "legend c crumble\n",
            "######\n#P...#\n#.c..#\n#....#\n######\n",
        );
        let id = &z
            .objects
            .iter()
            .find(|o| o.kind == ObjKind::Crumble)
            .unwrap()
            .id;
        let mut t = Terrain::new(&z);
        let there = |t: &Terrain| near(t, 36.0, 30.0, 4.0, 4.0).len() == 1;
        let p = near(&t, 36.0, 30.0, 4.0, 4.0)[0];
        assert_eq!((p.lo, p.hi), (V2::new(32.0, 32.0), V2::new(48.0, 38.0)));
        assert!(p.one_way);
        // Nobody on it: it stays.
        t.tick(DT, 0.0);
        assert!(there(&t));
        assert!(t.trigger_hazard(id) && !t.trigger_hazard(id));
        let mut turns = Vec::new();
        let mut was = t.hazard(id);
        for i in 1..=300 {
            t.tick(DT, 0.0);
            let now = t.hazard(id);
            let holds = matches!(now, Some(CrumbleStage::Solid | CrumbleStage::Shaking));
            assert_eq!(there(&t), holds);
            if now != was {
                turns.push(((i as f32 * DT * 20.0).round() / 20.0, now.unwrap()));
                was = now;
            }
        }
        use CrumbleStage::{Gone, Reforming, Solid};
        assert_eq!(turns, [(0.5, Gone), (4.0, Reforming), (4.4, Solid)]);
        assert!(t.trigger_hazard(id));
        assert_eq!(t.hazard("t/nothing"), None);
    }

    #[test]
    fn platforms_follow_the_clock() {
        let z = zone(
            "legend p platform 4 0 32\n",
            "############\n#...p......#\n#P.........#\n############\n",
        );
        let mut t = Terrain::new(&z);
        // 64 px at 32 px/s on average: there and back in 4 s.
        let start = V2::new(72.0, 32.0);
        let x = |c| platform_at(start, V2::new(64.0, 0.0), 4.0, c).x - start.x;
        assert_eq!(
            [0.0, 0.5, 1.0, 2.0, 3.0, 4.0].map(x),
            [0.0, 10.0, 32.0, 64.0, 32.0, 0.0]
        );
        assert_eq!(x(1.0 + 4.0e8), 32.0, "any day");
        // Its speed is the way of the last step: none known in the first.
        t.tick(0.5, 1.0e8 + 0.5);
        let at = |t: &Terrain| t.platforms().next().map(|(_, r, v)| (r, v)).unwrap();
        assert_eq!(at(&t), (Rect::new(59.0, 32.0, 46.0, 6.0), V2::ZERO));
        t.tick(0.5, 1.0e8 + 1.0);
        assert_eq!(
            at(&t),
            (Rect::new(81.0, 32.0, 46.0, 6.0), V2::new(44.0, 0.0))
        );
        let p = near(&t, 90.0, 34.0, 1.0, 1.0)[0];
        assert!(p.one_way && t.carries(p.block.unwrap()) == V2::new(44.0, 0.0));
        assert!(near(&t, 60.0, 34.0, 1.0, 1.0).is_empty(), "gone from there");
    }

    #[test]
    fn the_boxes_are_the_shipped_ones() {
        let props = assets("props/props.json");
        let find = |name: &str| {
            let p = &props[name];
            let nums = |k: &str| -> Vec<f32> {
                let n = p[k].as_array().unwrap().iter();
                n.map(|v| v.as_f64().unwrap() as f32).collect()
            };
            let (c, a) = (nums("collision"), nums("anchor"));
            Rect::new(c[0] - a[0], c[1] - a[1], c[2], c[3])
        };
        for gate in [
            "gate",
            "gate_crystal",
            "gate_foundry",
            "gate_gale",
            "gate_tide",
            "gate_dusk",
        ] {
            assert_eq!(find(gate), GATE, "{gate}");
        }
        assert_eq!(find("moving_platform"), PLATFORM);
        assert_eq!(find("crumble_ledge"), CRUMBLE);
        assert_eq!(find("conveyor"), BELT);
        for biome in ["foundry", "crystal", "dusk", "tide", "gale", "ruins"] {
            let text = assets(&format!("tiles/{biome}_tiles.json"));
            let cat = super::super::autotile::TileCatalog::from_json(&text.to_string()).unwrap();
            assert_eq!(cat.oneway_rect, [0.0, 0.0, TILE, LEDGE], "{biome}");
        }
    }
}
