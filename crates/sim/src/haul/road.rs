//! The road: pieces of `data/road.txt`, laid end to end. Which ones, in which shape, in whose stone and with whose foes follows
//! from the zone's id alone, so the zone and every screen have the same one.

use std::sync::OnceLock;

use super::HaulId;
use super::run::Load;
use crate::enemy_ai::defs::mix;
use crate::math::V2;
use crate::zone::{Biome, TILE, ZoneDef};
use coop_protocol::HaulSnap;

const PIECES: &str = include_str!("../../data/road.txt");

/// What a piece is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    Start,
    Gate,
    Planks,
    Thick,
    Draught,
    Hall,
    Slope,
    Lamps,
    Yard,
    Rest,
    Hoist,
    End,
}

impl Kind {
    /// What a road has in between. (The others have their places.)
    pub const SET: [Kind; 8] = [
        Kind::Gate,
        Kind::Planks,
        Kind::Thick,
        Kind::Draught,
        Kind::Hall,
        Kind::Slope,
        Kind::Lamps,
        Kind::Yard,
    ];

    fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "start" => Self::Start,
            "gate" => Self::Gate,
            "planks" => Self::Planks,
            "thick" => Self::Thick,
            "draught" => Self::Draught,
            "hall" => Self::Hall,
            "slope" => Self::Slope,
            "lamps" => Self::Lamps,
            "yard" => Self::Yard,
            "rest" => Self::Rest,
            "hoist" => Self::Hoist,
            "end" => Self::End,
            _ => return None,
        })
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Start => "Hob's Yard",
            Self::Gate => "The Low Gate",
            Self::Planks => "The Short Planks",
            Self::Thick => "The Thick",
            Self::Draught => "The Draught",
            Self::Hall => "The Waiting Hall",
            Self::Slope => "The Long Slope",
            Self::Lamps => "The Three Lamps",
            Self::Yard => "The Sunk Yard",
            Self::Rest => "The Halfway House",
            Self::Hoist => "The Long Hoist",
            Self::End => "Mile's End",
        }
    }
}

/// What keeps the cart where it is until it is seen to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    Push,
    Pour,
    Gate,
    Planks,
    Hall,
    Lamps,
    Rest,
    Hoist,
    End,
}

/// Ground that is different while the cart is on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpanKind {
    Thick,
    Draught,
    Slope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkKind {
    Winch,
    Shutter,
    /// At the cage: it goes along.
    Cage,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stop {
    pub what: What,
    pub x: f32,
    /// The middle of its grille, its hole, its door.
    pub over: f32,
    pub piece: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    pub kind: SpanKind,
    pub x0: f32,
    pub x1: f32,
    pub piece: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Work {
    pub kind: WorkKind,
    /// Its feet. (At the cage: from the cart's.)
    pub at: V2,
    pub piece: usize,
}

/// Where cans or planks are taken from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    pub load: Load,
    pub at: V2,
    pub piece: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    pub kind: Kind,
    pub shape: char,
    pub x0: f32,
    pub x1: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Road {
    pub zone: ZoneDef,
    pub pieces: Vec<Piece>,
    pub stops: Vec<Stop>,
    pub spans: Vec<Span>,
    pub works: Vec<Work>,
    pub spots: Vec<Spot>,
    /// Feet of the waylamps, and the piece each stands in.
    pub lamps: Vec<V2>,
    pub lamp_piece: Vec<usize>,
    /// Where the cart starts.
    pub from: f32,
    /// The road's height in every column (px), and the fires' places.
    pub floor: Vec<f32>,
    pub fires: Vec<V2>,
    /// The middles of the holes that she crosses on rails.
    pub rails: Vec<f32>,
    /// How high the cage goes (px).
    pub rise: f32,
}

// ---- The pieces as they are written ------------------------------------------------------------------------------------

#[derive(Debug, Clone)]
struct Plan {
    kind: Kind,
    shape: char,
    w: i32,
    lines: Vec<(&'static str, Vec<i32>, &'static str)>,
}

impl Plan {
    fn all(&self, key: &str) -> impl Iterator<Item = &(&'static str, Vec<i32>, &'static str)> {
        self.lines.iter().filter(move |l| l.0 == key)
    }
}

fn read(src: &'static str) -> Result<Vec<Plan>, String> {
    let mut out: Vec<Plan> = Vec::new();
    for (n, line) in src.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        let bad = || format!("road.txt:{}: {line}", n + 1);
        let (key, mut rest) = line.split_once(' ').ok_or_else(bad)?;
        if key == "piece" {
            let p: Vec<&str> = rest.split_whitespace().collect();
            let [kind, shape, w] = p[..] else {
                return Err(bad());
            };
            out.push(Plan {
                kind: Kind::parse(kind).ok_or_else(bad)?,
                shape: shape.chars().next().ok_or_else(bad)?,
                w: w.parse().map_err(|_| bad())?,
                lines: Vec::new(),
            });
            continue;
        }
        // Numbers first, then a word or a sentence.
        let mut nums = Vec::new();
        while let Some(v) = rest.split(' ').next().and_then(|w| w.parse().ok()) {
            nums.push(v);
            rest = rest.split_once(' ').map_or("", |r| r.1);
        }
        let want = match key {
            "rock" => 4,
            "ledge" | "pit" | "room" | "shaft" => 3,
            "rails" | "step" | "cask" | "planks" | "winch" | "shutter" | "lamp" | "span" => 2,
            "stop" | "over" | "sign" | "spawn" | "shrine" | "fire" | "cart" => 1,
            _ => return Err(bad()),
        };
        if nums.len() != want {
            return Err(bad());
        }
        (out.last_mut().ok_or_else(bad)?.lines).push((key, nums, rest));
    }
    Ok(out)
}

fn plans() -> &'static [Plan] {
    static ALL: OnceLock<Vec<Plan>> = OnceLock::new();
    ALL.get_or_init(|| read(PIECES).unwrap_or_else(|e| panic!("{e}")))
}

// ---- Which ones ---------------------------------------------------------------------------------------------------------

/// Set pieces before the rest, and after it.
pub const HALF: usize = 3;

/// A road in this stone, with these on it: on foot, in the air. `from`: the least level at which one meets them.
struct Stone {
    from: u16,
    biome: Biome,
    ground: &'static [&'static str],
    air: &'static [&'static str],
}

const STONES: [Stone; 5] = [
    Stone {
        from: 0,
        biome: Biome::Ruins,
        ground: &["shellgrub", "stonehorn", "anvilback"],
        air: &["gloam_moth"],
    },
    Stone {
        from: 0,
        biome: Biome::Foundry,
        ground: &["slagworm", "anvilback", "cinderpot"],
        air: &["sparkmite"],
    },
    Stone {
        from: 0,
        biome: Biome::Crystal,
        ground: &["shellgrub", "stonehorn", "wicklure"],
        air: &["gloam_moth", "sparkmite"],
    },
    Stone {
        from: 32,
        biome: Biome::Gale,
        ground: &["reelhook", "stonehorn", "ballastback"],
        air: &["galeshrike"],
    },
    Stone {
        from: 42,
        biome: Biome::Tide,
        ground: &["oarsman", "ballastback", "shellgrub"],
        air: &["knelljelly", "gloam_moth"],
    },
];

/// Foes that sleep in the road until a wave wants them: so many on foot, so many in the air.
pub const SLEEPERS: (usize, usize) = (20, 10);

fn stone(id: &HaulId) -> &'static Stone {
    let open: Vec<&Stone> = STONES.iter().filter(|s| s.from <= id.level).collect();
    open[mix(id.seed ^ 0x57_0e) as usize % open.len()]
}

/// The pieces of a road, from one end to the other.
fn course(id: &HaulId) -> Vec<&'static Plan> {
    let mut h = mix(id.seed ^ 0x1a3b_77c1);
    let mut dice = |n: usize| {
        h = mix(h ^ 0x9e37_79b9);
        h as usize % n
    };
    let mut left = Kind::SET.to_vec();
    let mut kinds = vec![Kind::Start];
    for half in 0..2 {
        for _ in 0..HALF {
            kinds.push(left.remove(dice(left.len())));
        }
        kinds.push([Kind::Rest, Kind::Hoist][half]);
    }
    kinds.push(Kind::End);
    let shape = |k: Kind, dice: &mut dyn FnMut(usize) -> usize| {
        let all: Vec<&Plan> = plans().iter().filter(|p| p.kind == k).collect();
        all[dice(all.len())]
    };
    kinds.into_iter().map(|k| shape(k, &mut dice)).collect()
}

// ---- Laying it ----------------------------------------------------------------------------------------------------------

/// Rock over the highest and under the lowest place, in tiles.
const MARGIN: i32 = 4;
/// How high the road's vault is.
const VAULT: i32 = 13;

/// The cells of a road that is being laid. Heights are in tiles over the first piece's road.
struct Canvas {
    w: i32,
    top: i32,
    h: i32,
    cells: Vec<char>,
}

impl Canvas {
    fn put(&mut self, x: i32, y: i32, c: char) {
        let row = self.top - y;
        if (0..self.w).contains(&x) && (0..self.h).contains(&row) {
            self.cells[(row * self.w + x) as usize] = c;
        }
    }

    fn get(&self, x: i32, y: i32) -> char {
        let row = self.top - y;
        if (0..self.w).contains(&x) && (0..self.h).contains(&row) {
            self.cells[(row * self.w + x) as usize]
        } else {
            '#'
        }
    }

    /// Feet of who stands `y` tiles high in column `x`.
    fn feet(&self, x: i32, y: i32) -> V2 {
        V2::new((x as f32 + 0.5) * TILE, (self.top - y + 1) as f32 * TILE)
    }
}

/// The height of a road's every column, from the start's.
fn levels(course: &[&Plan]) -> Vec<i32> {
    let mut out = Vec::new();
    let mut at = 0;
    for p in course {
        for x in 0..p.w {
            let steps = p.all("step").filter(|s| s.1[0] == x);
            at -= steps.map(|s| s.1[1]).sum::<i32>();
            out.push(at);
        }
    }
    out
}

impl Road {
    pub fn of_zone(zone: &str) -> Option<Self> {
        HaulId::parse(zone).map(|id| Self::build(&id))
    }

    pub fn build(id: &HaulId) -> Self {
        Self::lay(id, &course(id))
    }

    /// A road with one piece of every kind and shape there is, one after the other (tests, pictures).
    pub fn of_all(id: &HaulId) -> Self {
        let place = |k: Kind| (k == Kind::Hoist, k == Kind::End, k);
        let mut all: Vec<&Plan> = plans().iter().collect();
        all.sort_by_key(|p| (place(p.kind), p.shape));
        Self::lay(id, &all)
    }

    /// A road of just these (tests).
    pub fn of(id: &HaulId, pieces: &[(Kind, char)]) -> Self {
        let plan = |(k, shape): &(Kind, char)| {
            let is = |p: &&Plan| p.kind == *k && p.shape == *shape;
            plans().iter().find(is).expect("a piece of the road")
        };
        Self::lay(id, &pieces.iter().map(plan).collect::<Vec<_>>())
    }

    fn lay(id: &HaulId, course: &[&'static Plan]) -> Self {
        let level = levels(course);
        let w = level.len() as i32;
        let (mut hi, mut lo) = (0, 0);
        let mut x0 = 0;
        for p in course {
            for (i, l) in level[x0..x0 + p.w as usize].iter().enumerate() {
                let deep = (p.all("pit").chain(p.all("room")))
                    .filter(|r| (r.1[0]..r.1[0] + r.1[1]).contains(&(i as i32)))
                    .map(|r| r.1[2]);
                let high = p
                    .all("shaft")
                    .filter(|r| (r.1[0]..r.1[0] + r.1[1]).contains(&(i as i32)))
                    .map(|r| r.1[2]);
                lo = lo.min(l - deep.max().unwrap_or(0));
                hi = hi.max(l + high.max().unwrap_or(VAULT + 3));
            }
            x0 += p.w as usize;
        }
        let h = hi - lo + 2 * MARGIN;
        let mut c = Canvas {
            w,
            top: hi + MARGIN - 1,
            h,
            cells: vec!['#'; (w * h) as usize],
        };
        // The vault: a rough roof that never comes down on a ledge.
        for x in 1..w - 1 {
            let rough = mix(id.seed ^ (x as u32 / 3).wrapping_mul(0x51_7cc1)) % 4;
            let l = level[x as usize];
            for y in l..l + VAULT + rough as i32 {
                c.put(x, y, '.');
            }
        }
        let st = stone(id);
        let mut r = Road {
            zone: shell(),
            pieces: Vec::new(),
            stops: Vec::new(),
            spans: Vec::new(),
            works: Vec::new(),
            spots: Vec::new(),
            lamps: Vec::new(),
            lamp_piece: Vec::new(),
            from: 0.0,
            floor: Vec::new(),
            fires: Vec::new(),
            rails: Vec::new(),
            rise: 0.0,
        };
        let mut signs: Vec<&str> = Vec::new();
        let mut x0 = 0;
        for p in course {
            r.place(p, x0, &level, &mut c, &mut signs);
            x0 += p.w;
        }
        r.floor = (0..w).map(|x| c.feet(x, level[x as usize]).y).collect();
        // Who sleeps in it, all along the road.
        let (ground, air) = SLEEPERS;
        let n = ground + air;
        for i in 0..n {
            let mut x = 8 + (w - 16) * i as i32 / n as i32;
            while c.get(x, level[x as usize] + 1) != '.' {
                x += 1;
            }
            let of = match i % 3 {
                2 => AIR + i / 3 % st.air.len(),
                _ => i % st.ground.len(),
            };
            c.put(x, level[x as usize] + 1, letter(of));
        }
        r.zone = zone(id, st, &c, &signs);
        r
    }

    fn place(
        &mut self,
        p: &'static Plan,
        x0: i32,
        level: &[i32],
        c: &mut Canvas,
        signs: &mut Vec<&'static str>,
    ) {
        let piece = self.pieces.len();
        let px = |x: i32| x as f32 * TILE;
        let mid = |x: i32| px(x0 + x) + TILE / 2.0;
        let lv = |x: i32| level[(x0 + x).clamp(0, level.len() as i32 - 1) as usize];
        self.pieces.push(Piece {
            kind: p.kind,
            shape: p.shape,
            x0: px(x0),
            x1: px(x0 + p.w),
        });
        let mut fill = |x: i32, w: i32, lo: i32, hi: i32, with: char| {
            for x in x..x + w {
                for y in lo..hi {
                    c.put(x0 + x, lv(x) + y, with);
                }
            }
        };
        // Holes first, then what stands in them.
        for (key, n, _) in &p.lines {
            match *key {
                "shaft" => fill(n[0], n[1], 0, n[2], '.'),
                "room" => fill(n[0], n[1], -n[2], -2, '.'),
                "pit" => fill(n[0], n[1], -n[2], 0, '.'),
                _ => {}
            }
        }
        for (key, n, _) in &p.lines {
            match *key {
                "rails" => {
                    fill(n[0], n[1], -2, 0, '.');
                    let mid = px(x0 + n[0]) + px(n[1]) * 0.5;
                    self.rails.push(mid);
                }
                "rock" => fill(n[0], n[2], n[1], n[1] + n[3], '#'),
                // (Its top is a tile's top edge: `y` tiles over the road one stands on it.)
                "ledge" => fill(n[0], n[2], n[1] - 1, n[1], '='),
                _ => {}
            }
        }
        for (key, n, text) in &p.lines {
            let x = n[0];
            let stands = |y: i32| c.feet(x0 + x, lv(x) + y);
            match *key {
                "cask" | "planks" => self.spots.push(Spot {
                    load: if *key == "cask" {
                        Load::Can
                    } else {
                        Load::Plank
                    },
                    at: stands(n[1]),
                    piece,
                }),
                "winch" | "shutter" => self.works.push(Work {
                    kind: if *key == "winch" {
                        WorkKind::Winch
                    } else {
                        WorkKind::Shutter
                    },
                    at: stands(n[1]),
                    piece,
                }),
                "lamp" => {
                    self.lamps.push(stands(n[1]));
                    self.lamp_piece.push(piece);
                }
                "stop" => {
                    let what = match *text {
                        "push" => What::Push,
                        "pour" => What::Pour,
                        "gate" => What::Gate,
                        "planks" => What::Planks,
                        "hall" => What::Hall,
                        "lamps" => What::Lamps,
                        "rest" => What::Rest,
                        "hoist" => What::Hoist,
                        _ => What::End,
                    };
                    self.stops.push(Stop {
                        what,
                        x: mid(x),
                        over: mid(x),
                        piece,
                    });
                    if what == What::Hoist {
                        let up = lv(p.w - 1) - lv(x);
                        self.rise = up as f32 * TILE;
                        for side in [-CAGE_WINCH, CAGE_WINCH] {
                            self.works.push(Work {
                                kind: WorkKind::Cage,
                                at: V2::new(side, 0.0),
                                piece,
                            });
                        }
                    }
                }
                "over" => {
                    if let Some(s) = self.stops.last_mut() {
                        s.over = mid(x);
                    }
                }
                "span" => self.spans.push(Span {
                    kind: match *text {
                        "thick" => SpanKind::Thick,
                        "draught" => SpanKind::Draught,
                        _ => SpanKind::Slope,
                    },
                    x0: px(x0 + n[0]),
                    x1: px(x0 + n[1]),
                    piece,
                }),
                "cart" => self.from = mid(x),
                "fire" => self.fires.push(stands(0)),
                "spawn" => c.put(x0 + x, lv(x), 'P'),
                "shrine" => c.put(x0 + x, lv(x), 'S'),
                "sign" => {
                    c.put(x0 + x, lv(x), letter(SIGN + signs.len()));
                    signs.push(text);
                }
                _ => {}
            }
        }
    }

    // ---- Asked of it ----------------------------------------------------------------------------------------------

    fn floor_at(&self, x: f32) -> f32 {
        let i = (x / TILE).clamp(0.0, self.floor.len() as f32 - 1.0) as usize;
        self.floor.get(i).copied().unwrap_or_default()
    }

    /// The road's own height at `x` (what comes on foot stands there; over a hole it stands beside it).
    pub fn zone_floor(&self, x: f32) -> f32 {
        self.floor_at(x)
    }

    /// There is a hole in the road at `x`.
    pub fn is_open(&self, x: f32) -> bool {
        let (cx, cy) = ((x / TILE) as i32, (self.floor_at(x) / TILE) as i32);
        self.zone.cell(cx, cy) == crate::zone::Cell::Air
    }

    /// The road under the cart: over a step there lie boards, so she goes up and down it evenly.
    pub fn height(&self, x: f32) -> f32 {
        const OUT: f32 = 24.0;
        let (a, b) = (self.floor_at(x - OUT), self.floor_at(x + OUT));
        // (The end of the shaft is no step.)
        if (a - b).abs() > 3.0 * TILE || a == b {
            return self.floor_at(x);
        }
        // How far on it is from the one height to the other.
        let edge = (0..=6)
            .map(|i| x - OUT + i as f32 * OUT / 3.0)
            .find(|x| self.floor_at(*x) == b);
        let edge = edge.map_or(x, |e| (e / TILE).floor() * TILE);
        let k = ((x - edge + OUT) / (2.0 * OUT)).clamp(0.0, 1.0);
        a + (b - a) * k
    }

    fn hoist(&self) -> Option<(usize, &Stop)> {
        self.stops
            .iter()
            .enumerate()
            .find(|s| s.1.what == What::Hoist)
    }

    /// Where the cart stands: between her wheels.
    pub fn cart(&self, x: f32, lift: f32, stop: u8) -> V2 {
        if let Some((i, h)) = self.hoist()
            && x >= h.x - CAGE
            && x < h.x + CAGE_OUT
            && usize::from(stop) >= i
        {
            let up = if usize::from(stop) > i {
                self.rise
            } else {
                lift
            };
            return V2::new(x, self.floor_at(h.x) - up);
        }
        V2::new(x, self.height(x))
    }

    /// Where something let go of at `at` comes to lie: on what is under it, and never where nothing is.
    pub fn lands(&self, at: V2) -> V2 {
        let (w, h) = (self.zone.width, self.zone.height);
        let cx = ((at.x / TILE) as i32).clamp(0, w - 1);
        let top = ((at.y / TILE) as i32).clamp(0, h - 1);
        let under = |cx: i32| (top..h).find(|cy| self.zone.cell(cx, *cy) != crate::zone::Cell::Air);
        let near = (0..w).flat_map(|d| [cx - d, cx + d]);
        let found = near
            .filter(|x| (0..w).contains(x))
            .find_map(|x| Some((x, under(x)?)));
        match found {
            Some((x, y)) if x == cx => V2::new(at.x, y as f32 * TILE),
            Some((x, y)) => V2::new((x as f32 + 0.5) * TILE, y as f32 * TILE),
            None => at,
        }
    }

    /// Where one stands beside the cart: who comes to her under way, gets up again, or went up the chain.
    pub fn beside(&self, s: &HaulSnap) -> V2 {
        let cart = self.cart(s.x, s.lift, s.stop);
        // (In the cage, and on the ledge between it and the road up there, the ground is far below her.)
        if (self.floor_at(cart.x) - cart.y).abs() > 20.0 {
            let deck = self.cage(s).map_or(cart.x, |c| c.x - CAGE + 16.0);
            return V2::new((cart.x - 20.0).max(deck), cart.y - 2.0);
        }
        // (Not into a hole behind her.)
        let back = cart.x - 30.0;
        let at = if (self.floor_at(back) - cart.y).abs() < 20.0 && !self.is_open(back) {
            back
        } else {
            cart.x
        };
        V2::new(at, self.floor_at(at) - 1.0)
    }

    /// The middle of the cage's floor, from the moment the road has it.
    pub fn cage(&self, s: &HaulSnap) -> Option<V2> {
        let (i, h) = self.hoist()?;
        let up = match usize::from(s.stop) {
            n if n < i => 0.0,
            n if n > i => self.rise,
            _ => s.lift,
        };
        Some(V2::new(h.x, self.floor_at(h.x) - up))
    }

    /// Whether somebody at `feet` goes up with the cage: on its floor, not on the ground beside it.
    pub fn aboard(&self, s: &HaulSnap, feet: V2) -> bool {
        let deck = self.cage(s);
        deck.is_some_and(|c| (feet.x - c.x).abs() <= CAGE - 6.0 && feet.y <= c.y + 2.0)
    }

    /// Under the cage, where its chain comes down to the ground.
    pub fn chain(&self) -> Option<V2> {
        let (_, h) = self.hoist()?;
        Some(V2::new(h.x - CAGE - 3.0, self.floor_at(h.x)))
    }

    /// Where one stands to turn work `i`.
    pub fn work_at(&self, i: usize, s: &HaulSnap) -> Option<V2> {
        let w = self.works.get(i)?;
        match w.kind {
            WorkKind::Cage => self.cage(s).map(|c| c + w.at),
            _ => Some(w.at),
        }
    }

    pub fn in_span(&self, x: f32, kind: SpanKind) -> bool {
        self.span(x, kind).is_some()
    }

    pub fn span(&self, x: f32, kind: SpanKind) -> Option<&Span> {
        let on = |s: &&Span| s.kind == kind && (s.x0..s.x1).contains(&x);
        self.spans.iter().find(on)
    }

    pub fn piece_at(&self, x: f32) -> Option<(usize, &Piece)> {
        let mut all = self.pieces.iter().enumerate();
        all.find(|(_, p)| (p.x0..p.x1).contains(&x))
    }

    /// Where the dark doesn't come: at Hob's fire and in the Halfway House (x from, x to).
    pub fn homes(&self) -> [[f32; 2]; 2] {
        let rest = self.pieces.iter().find(|p| p.kind == Kind::Rest);
        let rest = rest.map_or([0.0, 0.0], |p| [p.x0, p.x1]);
        [[0.0, self.from + 40.0], rest]
    }

    pub fn is_homely(&self, x: f32) -> bool {
        self.homes().iter().any(|h| x >= h[0] && x < h[1])
    }

    /// Works of a stop's piece.
    pub fn works_of(&self, piece: usize) -> impl Iterator<Item = usize> + '_ {
        (0..self.works.len()).filter(move |i| self.works[*i].piece == piece)
    }

    pub fn lamps_of(&self, piece: usize) -> impl Iterator<Item = usize> + '_ {
        (0..self.lamps.len()).filter(move |i| self.lamp_piece[*i] == piece)
    }

    /// How much of the road lies behind a cart at `x` (0 to 1).
    pub fn way(&self, x: f32) -> f32 {
        let end = self.stops.last().map_or(x, |s| s.x);
        ((x - self.from) / (end - self.from).max(1.0)).clamp(0.0, 1.0)
    }
}

/// Half the cage's floor, how far past its middle the cart is still over it, and where its winches stand (px).
pub const CAGE: f32 = 62.0;
const CAGE_OUT: f32 = 8.5 * TILE;
const CAGE_WINCH: f32 = 54.0;

/// Chars for the legend: free ones, one for each number (from 0 on foes on foot, then those in the air, then the signs).
const AIR: usize = 100;
const SIGN: usize = 200;
fn letter(n: usize) -> char {
    char::from_u32(0x4e00 + n as u32).unwrap_or('?')
}

fn shell() -> ZoneDef {
    let src = "zone road\nname x\nbiome ruins\nmap 0 0\ngrid\n###\n#P#\n#.#\n###\nend\n";
    ZoneDef::parse(src).expect("a zone")
}

fn zone(id: &HaulId, st: &Stone, c: &Canvas, signs: &[&str]) -> ZoneDef {
    use std::fmt::Write as _;
    let mut src = format!(
        "zone road\nname {}\nbiome {}\nmap 0 0\nseed {}\n",
        super::NAME,
        st.biome.id(),
        id.seed
    );
    for (first, kinds) in [(0, st.ground), (AIR, st.air)] {
        for (i, k) in kinds.iter().enumerate() {
            let _ = writeln!(src, "legend {} enemy {k} summon", letter(first + i));
        }
    }
    for (i, text) in signs.iter().enumerate() {
        let _ = writeln!(src, "legend {} sign {text}", letter(SIGN + i));
    }
    src.push_str("grid\n");
    for row in c.cells.chunks(c.w as usize) {
        src.extend(row);
        src.push('\n');
    }
    src.push_str("end\n");
    let z = ZoneDef::parse(&src).unwrap_or_else(|e| panic!("the road {}: {e}", id.zone_id()));
    let mut z2 = z.walled_copy(&id.zone_id(), super::NAME);
    for o in &mut z2.objects {
        o.id = o.id.replacen("road", &z2.id, 1);
    }
    z2.map_pos = (-9000, 9000);
    z2
}
