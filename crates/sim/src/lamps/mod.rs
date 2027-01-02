//! Lamps of one's own (docs/OWN_LAMPS.md): where the dead posts stand and why each went out (`data/lamp_posts.txt`), what
//! is done about it ([`work`]), and what a world keeps of the lamps that burn there ([`book`]).
//!
//! What a lamp looks like is the game's affair: here its parts are numbers.

pub mod book;
pub mod work;

use std::collections::BTreeMap;
use std::sync::OnceLock;

use super::math::V2;
use super::zone::cell_feet;

const POSTS: &str = include_str!("../../data/lamp_posts.txt");

/// Most posts of one zone.
pub const MOST_POSTS: usize = 4;
/// Somebody is at a post within so many px beside it, and above or below it.
pub const AT_POST: (f32, f32) = (26.0, 30.0);

/// Why a lamp went out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Reason {
    /// No oil: a can stands somewhere in the zone.
    Dry,
    /// Something lives in it.
    Nested,
    /// The post leans: three blows in time.
    Crooked,
    /// A vine has grown into it: follow it, cut its knots.
    Choked,
    /// It burns only in company.
    Shy,
    /// It waits for a name: whose it was can be told from what lies around it.
    Named,
}

impl Reason {
    pub const ALL: [Reason; 6] = [
        Reason::Dry,
        Reason::Nested,
        Reason::Crooked,
        Reason::Choked,
        Reason::Shy,
        Reason::Named,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Reason::Dry => "dry",
            Reason::Nested => "nested",
            Reason::Crooked => "crooked",
            Reason::Choked => "choked",
            Reason::Shy => "shy",
            Reason::Named => "named",
        }
    }

    pub fn from_id(id: &str) -> Option<Reason> {
        Reason::ALL.into_iter().find(|r| r.id() == id)
    }

    /// How many places of its own it wants in the zone besides the post: the can; the knots; what lies about.
    pub const fn places(self) -> usize {
        match self {
            Reason::Dry => 1,
            Reason::Choked | Reason::Named => 3,
            Reason::Nested | Reason::Crooked | Reason::Shy => 0,
        }
    }
}

/// A place where a lamp can stand. Its number never changes, and worlds and saves keep it: a post that has to move keeps
/// its number, one that goes takes it along.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Post {
    pub id: u8,
    pub cell: (i32, i32),
    pub why: Reason,
    /// Other cells that belong to it ([`Reason::places`]).
    pub places: Vec<(i32, i32)>,
}

impl Post {
    pub fn feet(&self) -> V2 {
        cell_feet(self.cell.0, self.cell.1)
    }

    pub fn place(&self, i: usize) -> Option<V2> {
        self.places.get(i).map(|c| cell_feet(c.0, c.1))
    }

    /// The prop that says how the work on it stands ([`work::Work::state`]).
    pub fn prop(&self) -> String {
        format!("lamp/{}", self.id)
    }
}

/// The post a prop speaks of.
pub fn post_of_prop(id: &str) -> Option<u8> {
    id.strip_prefix("lamp/")?.parse().ok()
}

/// `zone id x y reason [x,y ...]`, one a line; `#` begins a remark.
pub fn parse(text: &str) -> Result<BTreeMap<String, Vec<Post>>, String> {
    let mut all: BTreeMap<String, Vec<Post>> = BTreeMap::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let post = |mut w: std::str::SplitWhitespace| -> Option<(String, Post)> {
            let zone = w.next()?.to_owned();
            let id = w.next()?.parse().ok()?;
            let cell = (w.next()?.parse().ok()?, w.next()?.parse().ok()?);
            let why = Reason::from_id(w.next()?)?;
            let places = w
                .map(|p| {
                    let (x, y) = p.split_once(',')?;
                    Some((x.parse().ok()?, y.parse().ok()?))
                })
                .collect::<Option<Vec<_>>>()?;
            let p = Post {
                id,
                cell,
                why,
                places,
            };
            (p.places.len() == why.places()).then_some((zone, p))
        };
        let (zone, p) = post(line.split_whitespace()).ok_or(format!("line {}: {line}", n + 1))?;
        let here = all.entry(zone).or_default();
        if here.iter().any(|o| o.id == p.id) || here.len() >= MOST_POSTS {
            return Err(format!("line {}: one too many: {line}", n + 1));
        }
        here.push(p);
    }
    Ok(all)
}

/// Every post there is, by zone.
pub fn posts() -> &'static BTreeMap<String, Vec<Post>> {
    static P: OnceLock<BTreeMap<String, Vec<Post>>> = OnceLock::new();
    P.get_or_init(|| parse(POSTS).expect("data/lamp_posts.txt is valid"))
}

pub fn posts_in(zone: &str) -> &'static [Post] {
    posts().get(zone).map_or(&[], Vec::as_slice)
}

pub fn post(zone: &str, id: u8) -> Option<&'static Post> {
    posts_in(zone).iter().find(|p| p.id == id)
}
