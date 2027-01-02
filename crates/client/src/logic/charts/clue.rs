//! What a chart says in words (docs/CHARTS.md#grades): what its picture leaves out. Everything here is read
//! off the level, so it is true wherever a place is, and it always leads to one place only.

use std::borrow::Cow;

use super::places::{Spot, VIEW_H, VIEW_W, on_planks};
use super::{Chart, Grade};
use crate::logic::loot::Rng;
use crate::logic::prof::data::prof;
use crate::logic::zone::{Cell, ObjKind, Station, ZoneDef};

/// What a thing in the picture is called. `None`: nothing to go by.
fn name(k: &ObjKind) -> Option<&str> {
    Some(match k {
        ObjKind::Node { kind, .. } => prof().node(kind)?.name.as_str(),
        ObjKind::Shrine => "the shrine",
        ObjKind::Chest { .. } => "the chest",
        ObjKind::Gate(_) => "the gate",
        ObjKind::Lever => "the lever",
        ObjKind::Sign(_) => "the notice",
        ObjKind::Waypoint => "the beacon",
        ObjKind::Vent { .. } => "the steam vent",
        ObjKind::Gust { .. } => "the wind vane",
        ObjKind::Updraft { .. } => "the grate that blows",
        ObjKind::Sounding => "the well",
        ObjKind::Wakelamp { .. } => "the wakelamp",
        ObjKind::Craft(id) if id == "campfire" => "the camp-fire",
        ObjKind::Station(Station::Forge) => "the forge",
        ObjKind::Prop(p) => match p.as_str() {
            "furnace" => "the furnace",
            "crucible" => "the crucible",
            "anvil_stack" => "the stack of anvils",
            "pipe_valve" => "the valve",
            "chime_post" => "the chime post",
            "harbour_lamp" => "the harbour lamp",
            "mooring_post" => "the mooring post",
            "diving_bell" => "the diving bell",
            "net_rack" => "the rack of nets",
            "wreck_rib" => "the ship's rib",
            "tide_bell" => "the tide bell",
            "tide_gauge" => "the tide gauge",
            "lock_gate_wheel" => "the lock wheel",
            "lead_stack" => "the stack of lead",
            "star_jar" => "the jar of stars",
            "rigger_winch" => "the winch",
            "loft_trunk" => "the trunk",
            "hat_stand" => "the hat stand",
            "great_reel" => "the great reel",
            "book_stack" => "the stack of books",
            "sheeted_table" => "the sheeted table",
            "sheeted_armchair" => "the sheeted chair",
            "stopped_clock" => "the stopped clock",
            "jar_of_buttons" => "the jar of buttons",
            _ => return None,
        },
        _ => return None,
    })
}

fn called(k: &ObjKind) -> Option<Cow<'_, str>> {
    let n = name(k)?;
    Some(match k {
        ObjKind::Node { .. } => Cow::Owned(format!("the {n}")),
        _ => Cow::Borrowed(n),
    })
}

pub fn number(n: i32) -> String {
    const WORDS: [&str; 21] = [
        "no",
        "one",
        "two",
        "three",
        "four",
        "five",
        "six",
        "seven",
        "eight",
        "nine",
        "ten",
        "eleven",
        "twelve",
        "thirteen",
        "fourteen",
        "fifteen",
        "sixteen",
        "seventeen",
        "eighteen",
        "nineteen",
        "twenty",
    ];
    let n = n.unsigned_abs();
    (WORDS.get(n as usize)).map_or_else(|| n.to_string(), |w| (*w).to_owned())
}

pub fn paces(n: i32) -> String {
    format!("{} pace{}", number(n), if n.abs() == 1 { "" } else { "s" })
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map_or_else(String::new, |f| f.to_uppercase().chain(c).collect())
}

fn side(dx: i32) -> &'static str {
    if dx < 0 { "left" } else { "right" }
}

/// " and two up", for a place `dy` tiles lower than where one counts from.
fn and_height(dy: i32) -> String {
    match dy {
        0 => String::new(),
        d if d < 0 => format!(", and {} up", number(d)),
        d => format!(", and {} down", number(d)),
    }
}

/// Whether somebody can stand there, by the look of it.
fn stands(z: &ZoneDef, (x, y): Spot) -> bool {
    z.view_cell(x, y + 1) != Cell::Air
        && z.cell(x, y) == Cell::Air
        && !z.looks_solid(x, y)
        && !z.looks_solid(x, y - 1)
}

/// Every place in the picture (its columns `left`) where one could stand.
fn standing(z: &ZoneDef, frame: Spot, left: (i32, i32)) -> Vec<Spot> {
    (0..VIEW_H)
        .flat_map(|j| (left.0..left.1).map(move |i| (frame.0 + i, frame.1 + j)))
        .filter(|s| stands(z, *s))
        .collect()
}

/// The thing in the picture that is nearest to the place, if one is near.
fn beside<'a>(z: &'a ZoneDef, c: &Chart) -> Option<(Cow<'a, str>, i32, i32)> {
    let (frame, at) = (c.frame(z), c.spot());
    let left = super::places::left_of(z, at, c.seed, c.grade);
    let seen = |o: Spot| {
        (left.0..left.1).contains(&(o.0 - frame.0)) && (0..VIEW_H).contains(&(o.1 - frame.1))
    };
    let all = z.objects.iter().filter(|o| seen(o.cell));
    let named = all.filter_map(|o| Some((called(&o.kind)?, at.0 - o.cell.0, at.1 - o.cell.1)));
    named
        // (Right on top of it there is no left or right.)
        .filter(|(_, dx, dy)| *dx != 0 && dx.abs() <= 16 && dy.abs() <= 9)
        .min_by_key(|(_, dx, dy)| dx.abs() + 3 * dy.abs())
}

/// The picture in a sentence or two, for who has it read to them: how it ends on either side, what stands in it from
/// left to right, and where a cross or a tear is. Only what anybody sees who looks at it.
pub fn picture(z: &ZoneDef, c: &Chart) -> String {
    let (frame, at) = (c.frame(z), c.spot());
    let left = super::places::left_of(z, at, c.seed, c.grade);
    let cols = (frame.0 + left.0, frame.0 + left.1 - 1);
    let rows = frame.1..frame.1 + VIEW_H;
    let mut things: Vec<(Spot, Cow<str>)> = (z.objects.iter())
        .filter(|o| (cols.0..=cols.1).contains(&o.cell.0) && rows.contains(&o.cell.1))
        .filter_map(|o| Some((o.cell, called(&o.kind)?)))
        .collect();
    things.sort_by_key(|t| t.0);
    let solid = |x: i32| rows.clone().filter(|y| z.looks_solid(x, *y)).count() * 3;
    let walled = |x: i32| solid(x) >= 2 * rows.len();
    let mut out = match (walled(cols.0), walled(cols.1)) {
        (true, true) => "The picture: walls on both sides".to_owned(),
        (true, false) => "The picture: a wall on the left, open on the right".to_owned(),
        (false, true) => "The picture: open on the left, a wall on the right".to_owned(),
        (false, false) => "The picture: open on both sides".to_owned(),
    };
    if things.is_empty() {
        out += ", and nothing in it to go by.";
    } else {
        out += ". In it, from left to right: ";
        let mut last: Option<Spot> = None;
        let said: Vec<String> = (things.iter())
            .map(|(cell, what)| {
                // (How far on from the one before, and whether up or down.)
                let on = last.map_or_else(String::new, |l| {
                    let (dx, dy) = (cell.0 - l.0, cell.1 - l.1);
                    match dx {
                        0 => format!(" {}", and_height(dy).trim_start_matches(", and ")),
                        _ => format!(" {} on{}", number(dx), and_height(dy).replace(", and", ",")),
                    }
                });
                last = Some(*cell);
                format!("{what}{on}")
            })
            .collect();
        out += &said.join("; ");
        out.push('.');
    }
    let from = |s: Spot| {
        let near = (things.iter().filter(|(o, _)| o.0 != s.0))
            .min_by_key(|(o, _)| (s.0 - o.0).abs() + 3 * (s.1 - o.1).abs());
        near.map(|(o, what)| {
            let (dx, dy) = (s.0 - o.0, s.1 - o.1);
            format!("{} {} of {what}{}", paces(dx), side(dx), and_height(dy))
        })
    };
    let middle = |x: i32| format!("{} from the left edge", paces(x - frame.0 + 1));
    match c.look(z).cross {
        Some(x) => {
            out += &format!(" The cross is {}.", from(x).unwrap_or_else(|| middle(x.0)));
        }
        None if left.0 > 0 && c.grade == Grade::Torn => {
            // (Nothing says how high a tear is.)
            if let Some((o, what)) = things.first() {
                out += &format!(" The tear is {} left of {what}.", paces(o.0 - cols.0));
            }
        }
        None if c.grade == Grade::Torn => {
            if let Some((o, what)) = things.last() {
                out += &format!(" The tear is {} right of {what}.", paces(cols.1 - o.0));
            }
        }
        None => {}
    }
    out
}

/// How a floor ends: at a wall, or at a drop.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Wall,
    Drop,
}

/// Paces to the end of the floor on one side (-1, 1), and what is there. `None`: it goes on for long.
fn end(z: &ZoneDef, at: Spot, side: i32) -> Option<(i32, End)> {
    (1..=14).find_map(|d| {
        let x = at.0 + side * d;
        if z.looks_solid(x, at.1) {
            Some((d, End::Wall))
        } else if z.view_cell(x, at.1 + 1) == Cell::Air {
            Some((d, End::Drop))
        } else {
            None
        }
    })
}

/// The cross of a chart that lies: somewhere in the picture one could well dig.
pub fn wrong_cross(z: &ZoneDef, c: &Chart) -> Spot {
    let (frame, at) = (c.frame(z), c.spot());
    let mut all = standing(z, frame, (1, VIEW_W - 1));
    all.retain(|s| {
        let (dx, dy) = ((s.0 - at.0).abs(), (s.1 - at.1).abs());
        (4..=10).contains(&dx) && dy <= 7 && s.1 - frame.1 > 0
    });
    if all.is_empty() {
        // (A floor so short: then it is off by its length, in the air.)
        let dx = if at.0 - frame.0 > VIEW_W / 2 { -5 } else { 5 };
        return (at.0 + dx, at.1);
    }
    all[Rng::new(c.seed ^ 0xc055).below(all.len() as u32) as usize]
}

/// Something true about a place, for a riddle.
#[derive(Debug, Clone, PartialEq)]
enum Fact<'a> {
    Planks(bool),
    /// What is overhead: 0 a low roof, 1 planks, 2 a roof out of reach, 3 nothing.
    Over(u8),
    /// The nearer end of the floor, and its side.
    Nearer(End, i32),
    /// A thing in the picture, and on which side of it.
    Beside(Cow<'a, str>, i32, i32, i32),
    /// Exactly so many paces to an end.
    Exact(End, i32, i32),
    /// Counted among those that are left: from the left, or from the top.
    Count(u8),
}

fn over(z: &ZoneDef, at: Spot) -> u8 {
    for d in 2..=10 {
        match z.view_cell(at.0, at.1 - d) {
            _ if z.looks_solid(at.0, at.1 - d) => return if d <= 3 { 0 } else { 2 },
            Cell::OneWay => return 1,
            _ => {}
        }
    }
    3
}

fn nearer(z: &ZoneDef, at: Spot) -> Option<(End, i32)> {
    match (end(z, at, -1), end(z, at, 1)) {
        (Some((l, e)), Some((r, _))) if l < r => Some((e, -1)),
        (Some((l, _)), Some((r, e))) if r < l => Some((e, 1)),
        (Some((_, e)), None) => Some((e, -1)),
        (None, Some((_, e))) => Some((e, 1)),
        _ => None,
    }
}

impl Fact<'_> {
    fn holds(&self, z: &ZoneDef, at: Spot) -> bool {
        match self {
            Fact::Planks(p) => on_planks(z, at) == *p,
            Fact::Over(o) => over(z, at) == *o,
            Fact::Nearer(e, s) => nearer(z, at) == Some((*e, *s)),
            Fact::Beside(_, x, y, s) => at.1 == *y && (at.0 - x).signum() == *s,
            Fact::Exact(e, s, n) => end(z, at, *s) == Some((*n, *e)),
            Fact::Count(_) => true,
        }
    }

    fn say(&self, seed: u32) -> String {
        let pick = |a: &[&str]| a[(seed / 7) as usize % a.len()].to_owned();
        match self {
            Fact::Planks(false) => pick(&[
                "I lie deep in the floor, like a turnip.",
                "A thick floor keeps me.",
            ]),
            Fact::Planks(true) => pick(&[
                "I hang under thin boards. Stand on them and knock.",
                "Thin planks keep me. Stand on them.",
            ]),
            Fact::Over(0) => "Mind your head above me.".to_owned(),
            Fact::Over(1) => "Somebody could walk over me, on a board.".to_owned(),
            Fact::Over(2) => "There's a roof over me, out of reach.".to_owned(),
            Fact::Over(_) => "Above me there's a great deal of nothing.".to_owned(),
            Fact::Nearer(End::Wall, s) => {
                format!("The wall on the {} is the nearer one.", side(*s))
            }
            Fact::Nearer(End::Drop, s) => {
                format!("The near edge is on the {}. Don't.", side(*s))
            }
            Fact::Beside(what, _, _, s) => {
                format!("I share a floor with {what}, and keep to the {}.", side(*s))
            }
            Fact::Exact(End::Wall, s, n) => {
                format!("From me to the wall on the {}: {}.", side(*s), paces(*n))
            }
            Fact::Exact(End::Drop, s, n) => {
                format!(
                    "The floor on the {} gives up after {}.",
                    side(*s),
                    paces(*n)
                )
            }
            Fact::Count(n) => {
                const NTH: [&str; 5] = ["first", "second", "third", "fourth", "fifth"];
                let nth = NTH.get(usize::from(*n)).copied().unwrap_or("last");
                format!("There are others like me. From the left, and from the top, I'm the {nth}.")
            }
        }
    }
}

/// The places that are `at`, more or less.
fn same(a: Spot, b: Spot) -> bool {
    a.1 == b.1 && (a.0 - b.0).abs() <= 1
}

/// What a riddle needs to lead to one place of its picture: as little as will do, the vague things first.
fn riddle<'a>(z: &'a ZoneDef, c: &Chart) -> Vec<Fact<'a>> {
    let (frame, at) = (c.frame(z), c.spot());
    let left = super::places::left_of(z, at, c.seed, c.grade);
    let mut open = standing(z, frame, left);
    let mut facts = Vec::new();
    let mut offer = vec![Fact::Planks(on_planks(z, at)), Fact::Over(over(z, at))];
    if let Some((e, s)) = nearer(z, at) {
        offer.push(Fact::Nearer(e, s));
    }
    if let Some((what, dx, 0)) = beside(z, c) {
        offer.push(Fact::Beside(what, at.0 - dx, at.1, dx.signum()));
    }
    for s in [-1, 1] {
        if let Some((n, e)) = end(z, at, s) {
            offer.push(Fact::Exact(e, s, n));
        }
    }
    for f in offer {
        if open.iter().all(|s| same(*s, at)) {
            break;
        }
        let before = open.len();
        let rest: Vec<Spot> = open.iter().copied().filter(|s| f.holds(z, *s)).collect();
        // (Two lines at least, whatever they are worth.)
        if rest.len() < before || facts.len() < 2 {
            open = rest;
            facts.push(f);
        }
    }
    if !open.iter().all(|s| same(*s, at)) {
        // Runs of places next to each other are one. Those on one column are told by their height.
        open.sort_unstable();
        let mut groups: Vec<Spot> = Vec::new();
        for s in open {
            if !groups.iter().any(|g| same(*g, s)) {
                groups.push(s);
            }
        }
        let n = groups.iter().position(|g| same(*g, at)).unwrap_or(0);
        facts.push(Fact::Count(n as u8));
    }
    facts
}

/// What stands on the chart, line by line.
pub fn lines(z: &ZoneDef, c: &Chart, region: &str) -> Vec<String> {
    let at = c.spot();
    let named = |z: &ZoneDef| format!("In small letters: {}.", z.name);
    let in_region = || format!("In small letters: somewhere in {region}.");
    match c.grade {
        Grade::Plain => vec![named(z), "The cross is where it should be.".to_owned()],
        Grade::Faded => {
            let mut v = vec![in_region(), "The cross has been rubbed out.".to_owned()];
            v.push(match beside(z, c) {
                Some((what, dx, dy)) => format!(
                    "Beside it: \"{} {} of {what}{}.\"",
                    capital(&paces(dx)),
                    side(dx),
                    and_height(dy)
                ),
                None => by_the_ends(z, at),
            });
            v
        }
        Grade::Crooked => {
            let cross = wrong_cross(z, c);
            let (dx, dy) = (at.0 - cross.0, at.1 - cross.1);
            vec![
                in_region(),
                format!(
                    "On the back: \"The cross lies. Go {} to the {}{}.\"",
                    paces(dx),
                    side(dx),
                    and_height(dy)
                ),
            ]
        }
        Grade::Torn => {
            let (frame, left) = (c.frame(z), super::places::left_of(z, at, c.seed, c.grade));
            let (n, s) = if left.0 > 0 {
                (frame.0 + left.0 - at.0, "left")
            } else {
                (at.0 - (frame.0 + left.1 - 1), "right")
            };
            let high = at.1 - frame.1 + 1;
            vec![
                format!("Somewhere in {region}. The {s} is torn off, and the cross with it."),
                format!(
                    "On what is left: \"{} past the tear, {} below the upper edge.\"",
                    capital(&paces(n)),
                    paces(high),
                ),
            ]
        }
        Grade::Riddled => {
            let mut v = vec![format!("Somewhere in {region}, and a riddle:")];
            v.extend(riddle(z, c).iter().map(|f| f.say(c.seed)));
            v
        }
    }
}

/// The nearer end of the floor: how far, what, and on which side.
fn nearest_end(z: &ZoneDef, at: Spot) -> Option<(i32, End, i32)> {
    [-1, 1]
        .into_iter()
        .filter_map(|s| end(z, at, s).map(|(n, e)| (n, e, s)))
        .min_by_key(|(n, ..)| *n)
}

/// Whether the words of a chart of `at` with this `seed` lead to one place. (A riddle counts if need be; what lies and
/// what is torn says how far. Only faded ones may fit two: as many notices, or floors that end after two paces.)
pub fn tells(z: &ZoneDef, at: Spot, seed: u32, grade: Grade) -> bool {
    let c = Chart {
        id: 0,
        grade,
        zone: z.id.clone(),
        x: at.0,
        y: at.1,
        seed,
        leg: 1,
        of: 1,
    };
    grade != Grade::Faded || one_place(z, &c)
}

/// Whether the words of a faded chart fit no other place in its picture.
pub(super) fn one_place(z: &ZoneDef, c: &Chart) -> bool {
    let (frame, at) = (c.frame(z), c.spot());
    let fits: Box<dyn Fn(Spot) -> bool> = match beside(z, c) {
        Some((what, dx, dy)) => Box::new(move |s| {
            let same = |k| called(k).is_some_and(|n| n == what);
            let from = (s.0 - dx, s.1 - dy);
            (z.objects.iter()).any(|o| o.cell == from && same(&o.kind))
        }),
        None => Box::new(|s| nearest_end(z, s) == nearest_end(z, at)),
    };
    let all = standing(z, frame, (0, VIEW_W));
    all.into_iter().all(|s| same(s, at) || !fits(s))
}

/// A place with nothing beside it, by where its floor ends.
fn by_the_ends(z: &ZoneDef, at: Spot) -> String {
    let what = |e: End| match e {
        End::Wall => "wall",
        End::Drop => "edge",
    };
    match nearest_end(z, at) {
        Some((n, e, s)) => format!(
            "Beside it: \"{} from the {} on the {}.\"",
            capital(&paces(n)),
            what(e),
            side(s)
        ),
        None => "Beside it: \"In the middle. Right in the middle.\"".to_owned(),
    }
}

#[cfg(test)]
pub(super) fn leads_to(z: &ZoneDef, c: &Chart) -> Vec<Spot> {
    let left = super::places::left_of(z, c.spot(), c.seed, c.grade);
    let facts = riddle(z, c);
    let mut all = standing(z, c.frame(z), left);
    all.retain(|s| facts.iter().all(|f| f.holds(z, *s)));
    match facts.last() {
        Some(Fact::Count(n)) => {
            all.sort_unstable();
            let mut groups: Vec<Spot> = Vec::new();
            for s in all {
                if !groups.iter().any(|g| same(*g, s)) {
                    groups.push(s);
                }
            }
            groups.get(usize::from(*n)).copied().into_iter().collect()
        }
        _ => all,
    }
}
