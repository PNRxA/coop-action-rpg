//! A room's arrangement and the placement rules: the grid, mounts, collisions, surfaces, the
//! reserved corners (the trophy board, the door) and the furnishing budget.
//!
//! The grid is [`GRID_W`] x [`GRID_H`] cells of 8 px over the room's inside; a piece's position
//! is the cell of its bottom-left corner, `y` counted up from the floor (0 = standing on it).
//! Three planes don't collide with each other: the floor plane (floor pieces and small pieces
//! standing on surfaces), the wall plane (wall and ceiling pieces) and rugs.

use serde::{Deserialize, Serialize};

use super::catalog::{Catalog, Func, FurnDef, Mount};

/// Room grid size (cells of 8 px): 88 x 32 = 704 x 256 px inside the walls.
pub const GRID_W: u8 = 88;
pub const GRID_H: u8 = 32;
/// The trophy board (wall plane): cells x < 18, y >= 3 are its.
pub const BOARD_X1: u8 = 18;
pub const BOARD_Y0: u8 = 3;
/// The door and the ledger (floor and rugs; the wall above the door up to `DOOR_H`): x >= 76.
pub const DOOR_X0: u8 = 76;
pub const DOOR_H: u8 = 8;
/// Budget: points (each piece's `cost`), pieces, lights.
pub const BUDGET: u32 = 90;
pub const MAX_PIECES: usize = 48;
pub const MAX_LIGHTS: usize = 8;

/// One placed piece.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Placed {
    /// Catalogue key.
    pub key: String,
    pub x: u8,
    pub y: u8,
    /// Bit 0: flipped (mirrored).
    pub flags: u8,
    /// Item ids it displays (weapon rack, relic shelf).
    pub shown: Vec<u16>,
    /// Text it shows (a mannequin's outfit code).
    pub text: String,
}

impl Placed {
    pub fn new(key: &str, x: u8, y: u8) -> Self {
        Self {
            key: key.to_owned(),
            x,
            y,
            ..Default::default()
        }
    }

    pub fn flipped(&self) -> bool {
        self.flags & 1 != 0
    }
}

/// The arrangement: pieces in placing order (supports before what stands on them) and styles.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Room {
    pub items: Vec<Placed>,
    pub wall: u8,
    pub floor: u8,
    pub mood: u8,
    pub music: u8,
}

impl Default for Room {
    /// A new lodging: the starter set (a cot, a stool, a crate with a lamp on it).
    fn default() -> Self {
        Self {
            items: vec![
                Placed::new("straw_cot", 26, 0),
                Placed::new("pine_crate", 34, 0),
                Placed::new("tallow_lamp", 34, 2),
                Placed::new("plain_stool", 40, 0),
            ],
            wall: 0,
            floor: 0,
            mood: 0,
            music: 0,
        }
    }
}

/// Why a piece can't go there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceError {
    Unknown,
    OutOfRoom,
    /// The trophy board or the door's corner.
    Reserved,
    /// Overlaps the piece with this index.
    Overlap(usize),
    /// Floor pieces stand on the floor; small ones on the floor or a surface.
    NoSupport,
    /// Wall pieces hang between floor and ceiling; ceiling ones from the ceiling.
    BadMount,
    OverBudget,
    TooManyPieces,
    TooManyLights,
    /// The room already has as many of this kind as it may.
    Limit(Func),
    /// You don't own another one.
    NotOwned,
    /// Something stands on it.
    Supports,
}

impl std::fmt::Display for PlaceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            PlaceError::Unknown => "unknown piece".to_owned(),
            PlaceError::OutOfRoom => "doesn't fit there".to_owned(),
            PlaceError::Reserved => "that spot is kept clear (trophies, the door)".to_owned(),
            PlaceError::Overlap(_) => "something is in the way".to_owned(),
            PlaceError::NoSupport => "it needs the floor or a table under it".to_owned(),
            PlaceError::BadMount => "it hangs on the wall or from the ceiling".to_owned(),
            PlaceError::OverBudget => format!("over the room's budget ({BUDGET} points)"),
            PlaceError::TooManyPieces => format!("the room holds at most {MAX_PIECES} pieces"),
            PlaceError::TooManyLights => format!("at most {MAX_LIGHTS} lights in a room"),
            PlaceError::Limit(f) => format!(
                "a room holds {} of those at most",
                f.limit().unwrap_or(usize::MAX)
            ),
            PlaceError::NotOwned => "you don't have another one".to_owned(),
            PlaceError::Supports => "something stands on it".to_owned(),
        };
        f.write_str(&s)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Plane {
    Floor,
    Wall,
    Rug,
}

fn plane(m: Mount) -> Plane {
    match m {
        Mount::Floor | Mount::Small => Plane::Floor,
        Mount::Wall | Mount::Ceiling => Plane::Wall,
        Mount::Rug => Plane::Rug,
    }
}

/// Cell rectangle `[x0, x1) x [y0, y1)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rect {
    pub x0: u8,
    pub y0: u8,
    pub x1: u8,
    pub y1: u8,
}

impl Rect {
    fn of(d: &FurnDef, x: u8, y: u8) -> Rect {
        Rect {
            x0: x,
            y0: y,
            x1: x.saturating_add(d.w),
            y1: y.saturating_add(d.h),
        }
    }

    fn overlaps(&self, o: &Rect) -> bool {
        self.x0 < o.x1 && o.x0 < self.x1 && self.y0 < o.y1 && o.y0 < self.y1
    }
}

impl Room {
    pub fn rect(&self, cat: &Catalog, i: usize) -> Option<Rect> {
        let p = self.items.get(i)?;
        let d = cat.get(&p.key)?;
        Some(Rect::of(d, p.x, p.y))
    }

    /// Budget points in use.
    pub fn budget_used(&self, cat: &Catalog) -> u32 {
        self.items
            .iter()
            .filter_map(|p| cat.get(&p.key))
            .map(|d| u32::from(d.cost))
            .sum()
    }

    pub fn lights(&self, cat: &Catalog) -> usize {
        self.items
            .iter()
            .filter_map(|p| cat.get(&p.key))
            .filter(|d| d.light.is_some())
            .count()
    }

    pub fn count_of(&self, key: &str) -> usize {
        self.items.iter().filter(|p| p.key == key).count()
    }

    fn count_func(&self, cat: &Catalog, f: Func) -> usize {
        self.items
            .iter()
            .filter_map(|p| cat.get(&p.key))
            .filter(|d| d.is(f))
            .count()
    }

    /// Pieces standing on piece `i` (small pieces on a surface).
    pub fn resting_on(&self, cat: &Catalog, i: usize) -> Vec<usize> {
        let Some(r) = self.rect(cat, i) else {
            return Vec::new();
        };
        let surface = self
            .items
            .get(i)
            .and_then(|p| cat.get(&p.key))
            .is_some_and(|d| d.is(Func::Surface));
        if !surface {
            return Vec::new();
        }
        (0..self.items.len())
            .filter(|&j| j != i)
            .filter(|&j| {
                let Some(d) = cat.get(&self.items[j].key) else {
                    return false;
                };
                let o = Rect::of(d, self.items[j].x, self.items[j].y);
                d.mount == Mount::Small && o.y0 == r.y1 && o.x0 >= r.x0 && o.x1 <= r.x1
            })
            .collect()
    }

    /// Can `d` go at (x, y), ignoring piece `ignore` (the one being moved)? Checks the room,
    /// the reserved corners, the mount, collisions, the budget and the per-room limits (not
    /// ownership: see [`Room::place`]).
    pub fn check(
        &self,
        cat: &Catalog,
        d: &FurnDef,
        x: u8,
        y: u8,
        ignore: Option<usize>,
    ) -> Result<(), PlaceError> {
        let r = Rect::of(d, x, y);
        if r.x1 > GRID_W || r.y1 > GRID_H {
            return Err(PlaceError::OutOfRoom);
        }
        let pl = plane(d.mount);
        match d.mount {
            Mount::Floor | Mount::Rug => {
                if y != 0 {
                    return Err(PlaceError::NoSupport);
                }
            }
            Mount::Small => {
                if y != 0 && !self.supported(cat, &r, ignore) {
                    return Err(PlaceError::NoSupport);
                }
            }
            Mount::Wall => {
                if y < 2 || r.y1 > GRID_H - 1 {
                    return Err(PlaceError::BadMount);
                }
            }
            Mount::Ceiling => {
                if r.y1 != GRID_H {
                    return Err(PlaceError::BadMount);
                }
            }
        }
        match pl {
            Plane::Wall => {
                if r.x0 < BOARD_X1 && r.y1 > BOARD_Y0 {
                    return Err(PlaceError::Reserved);
                }
                if r.x1 > DOOR_X0 && r.y0 < DOOR_H {
                    return Err(PlaceError::Reserved);
                }
            }
            Plane::Floor | Plane::Rug => {
                if r.x1 > DOOR_X0 {
                    return Err(PlaceError::Reserved);
                }
            }
        }
        for (j, p) in self.items.iter().enumerate() {
            if Some(j) == ignore {
                continue;
            }
            let Some(o) = cat.get(&p.key) else { continue };
            if plane(o.mount) == pl && Rect::of(o, p.x, p.y).overlaps(&r) {
                return Err(PlaceError::Overlap(j));
            }
        }
        // Budget and limits (a moved piece is already counted).
        if ignore.is_none() {
            if self.items.len() >= MAX_PIECES {
                return Err(PlaceError::TooManyPieces);
            }
            if self.budget_used(cat) + u32::from(d.cost) > BUDGET {
                return Err(PlaceError::OverBudget);
            }
            if d.light.is_some() && self.lights(cat) >= MAX_LIGHTS {
                return Err(PlaceError::TooManyLights);
            }
            if let Some(f) = d.func
                && let Some(lim) = f.limit()
                && self.count_func(cat, f) >= lim
            {
                return Err(PlaceError::Limit(f));
            }
        }
        Ok(())
    }

    fn supported(&self, cat: &Catalog, r: &Rect, ignore: Option<usize>) -> bool {
        self.items.iter().enumerate().any(|(j, p)| {
            if Some(j) == ignore {
                return false;
            }
            let Some(o) = cat.get(&p.key) else {
                return false;
            };
            let s = Rect::of(o, p.x, p.y);
            o.is(Func::Surface) && s.y1 == r.y0 && s.x0 <= r.x0 && r.x1 <= s.x1
        })
    }

    /// Places a piece the owner has (`owned` = how many of it they own).
    pub fn place(
        &mut self,
        cat: &Catalog,
        key: &str,
        x: u8,
        y: u8,
        flags: u8,
        owned: usize,
    ) -> Result<usize, PlaceError> {
        let d = cat.get(key).ok_or(PlaceError::Unknown)?;
        if self.count_of(key) >= owned {
            return Err(PlaceError::NotOwned);
        }
        self.check(cat, d, x, y, None)?;
        self.items.push(Placed {
            key: key.to_owned(),
            x,
            y,
            flags: flags & 1,
            ..Default::default()
        });
        Ok(self.items.len() - 1)
    }

    /// Moves piece `i` (what stands on it can't be left floating: move it off first).
    pub fn move_to(&mut self, cat: &Catalog, i: usize, x: u8, y: u8) -> Result<(), PlaceError> {
        let p = self.items.get(i).ok_or(PlaceError::Unknown)?;
        let d = cat.get(&p.key).ok_or(PlaceError::Unknown)?;
        if (p.x, p.y) == (x, y) {
            return Ok(());
        }
        if !self.resting_on(cat, i).is_empty() {
            return Err(PlaceError::Supports);
        }
        self.check(cat, d, x, y, Some(i))?;
        let p = &mut self.items[i];
        p.x = x;
        p.y = y;
        // Keep supports before what stands on them: a small piece moved onto a surface goes last.
        if y > 0 && d.mount == Mount::Small {
            let p = self.items.remove(i);
            self.items.push(p);
        }
        Ok(())
    }

    pub fn flip(&mut self, i: usize) {
        if let Some(p) = self.items.get_mut(i) {
            p.flags ^= 1;
        }
    }

    /// Takes piece `i` back into storage.
    pub fn remove(&mut self, cat: &Catalog, i: usize) -> Result<Placed, PlaceError> {
        if i >= self.items.len() {
            return Err(PlaceError::Unknown);
        }
        if !self.resting_on(cat, i).is_empty() {
            return Err(PlaceError::Supports);
        }
        Ok(self.items.remove(i))
    }

    /// The piece whose rectangle covers cell (x, y), front-most first (floor, then wall, then
    /// rugs; later placed first).
    pub fn at(&self, cat: &Catalog, x: u8, y: u8) -> Option<usize> {
        let cell = Rect {
            x0: x,
            y0: y,
            x1: x + 1,
            y1: y + 1,
        };
        for want in [Plane::Floor, Plane::Wall, Plane::Rug] {
            for (i, p) in self.items.iter().enumerate().rev() {
                let Some(d) = cat.get(&p.key) else { continue };
                if plane(d.mount) == want && Rect::of(d, p.x, p.y).overlaps(&cell) {
                    return Some(i);
                }
            }
        }
        None
    }

    /// Where `d` would rest if dropped with its left edge at `x` and its bottom near `y`: floor
    /// pieces on the floor, small ones on the highest surface under them (or the floor), ceiling
    /// pieces from the ceiling, wall pieces where asked (clamped between floor and ceiling).
    pub fn snap(
        &self,
        cat: &Catalog,
        d: &FurnDef,
        x: u8,
        y: u8,
        ignore: Option<usize>,
    ) -> (u8, u8) {
        let x = x.min(GRID_W.saturating_sub(d.w));
        let y = match d.mount {
            Mount::Floor | Mount::Rug => 0,
            Mount::Ceiling => GRID_H - d.h,
            Mount::Wall => y.clamp(2, GRID_H - 1 - d.h),
            Mount::Small => {
                let r = Rect::of(d, x, 0);
                self.items
                    .iter()
                    .enumerate()
                    .filter(|(j, _)| Some(*j) != ignore)
                    .filter_map(|(_, p)| {
                        let o = cat.get(&p.key)?;
                        let s = Rect::of(o, p.x, p.y);
                        (o.is(Func::Surface)
                            && s.x0 <= r.x0
                            && r.x1 <= s.x1
                            && s.y1 <= y.max(1) + 2)
                            .then_some(s.y1)
                    })
                    .max()
                    .unwrap_or(0)
            }
        };
        (x, y)
    }

    /// Drops what doesn't fit the rules any more (an old save, a piece no longer owned), keeps
    /// the rest in order. Returns how many were dropped.
    pub fn sanitize(&mut self, cat: &Catalog, owned: impl Fn(&str) -> usize) -> usize {
        let before = self.items.len();
        let items = std::mem::take(&mut self.items);
        for p in items {
            let Some(d) = cat.get(&p.key) else { continue };
            if self.count_of(&p.key) >= owned(&p.key) {
                continue;
            }
            if self.check(cat, d, p.x, p.y, None).is_ok() {
                self.items.push(p);
            }
        }
        self.wall = self.wall.min(cat.walls.len().saturating_sub(1) as u8);
        self.floor = self.floor.min(cat.floors.len().saturating_sub(1) as u8);
        self.mood = self.mood.min(super::catalog::MOODS.len() as u8 - 1);
        self.music = self.music.min(super::catalog::MUSIC.len() as u8 - 1);
        before - self.items.len()
    }
}

#[cfg(test)]
mod tests {
    use super::super::catalog::catalog;
    use super::*;

    const LOTS: usize = 9;

    fn empty() -> Room {
        Room {
            items: Vec::new(),
            ..Room::default()
        }
    }

    #[test]
    fn the_starter_room_is_valid() {
        let cat = catalog();
        let mut r = Room::default();
        assert_eq!(r.sanitize(cat, |_| 1), 0);
        assert_eq!(r.items.len(), 4);
        // The lamp stands on the crate.
        let crate_i = r.items.iter().position(|p| p.key == "pine_crate").unwrap();
        assert_eq!(r.resting_on(cat, crate_i).len(), 1);
    }

    #[test]
    fn floor_wall_ceiling_and_rugs_follow_their_mounts() {
        let cat = catalog();
        let mut r = empty();
        assert_eq!(
            r.place(cat, "oak_table", 20, 3, 0, LOTS),
            Err(PlaceError::NoSupport)
        );
        r.place(cat, "oak_table", 20, 0, 0, LOTS).unwrap();
        // A wall piece can't stand on the floor or touch the ceiling.
        assert_eq!(
            r.place(cat, "old_map", 30, 0, 0, LOTS),
            Err(PlaceError::BadMount)
        );
        assert_eq!(
            r.place(cat, "old_map", 30, GRID_H - 3, 0, LOTS),
            Err(PlaceError::BadMount)
        );
        r.place(cat, "old_map", 30, 12, 0, LOTS).unwrap();
        // Ceiling pieces hang from the ceiling.
        assert_eq!(
            r.place(cat, "hanging_lantern", 40, 10, 0, LOTS),
            Err(PlaceError::BadMount)
        );
        r.place(cat, "hanging_lantern", 40, GRID_H - 4, 0, LOTS)
            .unwrap();
        // A rug lies under the table: different planes don't collide.
        r.place(cat, "patchwork_rug", 19, 0, 0, LOTS).unwrap();
        // A map behind the table's legs is fine too (wall plane vs floor plane).
        assert!(
            r.check(cat, cat.get("old_map").unwrap(), 20, 3, None)
                .is_ok()
        );
    }

    #[test]
    fn pieces_collide_within_a_plane() {
        let cat = catalog();
        let mut r = empty();
        r.place(cat, "pine_bench", 20, 0, 0, LOTS).unwrap();
        assert_eq!(
            r.place(cat, "plain_stool", 22, 0, 0, LOTS),
            Err(PlaceError::Overlap(0))
        );
        // Right next to it is fine (rectangles are half-open).
        r.place(cat, "plain_stool", 25, 0, 0, LOTS).unwrap();
        r.place(cat, "woven_rug", 20, 0, 0, LOTS).unwrap();
        assert!(matches!(
            r.place(cat, "blue_runner", 24, 0, 0, LOTS),
            Err(PlaceError::Overlap(_))
        ));
    }

    #[test]
    fn small_pieces_stand_on_surfaces_and_hold_them_in_place() {
        let cat = catalog();
        let mut r = empty();
        let t = r.place(cat, "oak_table", 20, 0, 0, LOTS).unwrap();
        // Only small pieces go on a table, and only fully on it.
        assert_eq!(
            r.place(cat, "plain_stool", 21, 2, 0, LOTS),
            Err(PlaceError::NoSupport)
        );
        assert_eq!(
            r.place(cat, "candle_pair", 24, 2, 0, LOTS),
            Err(PlaceError::NoSupport)
        );
        let c = r.place(cat, "candle_pair", 21, 2, 0, LOTS).unwrap();
        assert_eq!(r.resting_on(cat, t), vec![c]);
        // The table can't be moved or stored with candles on it.
        assert_eq!(r.move_to(cat, t, 40, 0), Err(PlaceError::Supports));
        assert_eq!(r.remove(cat, t), Err(PlaceError::Supports));
        // Snapping finds the table top.
        let d = cat.get("blue_vase").unwrap();
        assert_eq!(r.snap(cat, d, 23, 1, None), (23, 2));
        assert_eq!(r.snap(cat, d, 50, 1, None), (50, 0));
        r.remove(cat, c).unwrap();
        r.move_to(cat, t, 40, 0).unwrap();
    }

    #[test]
    fn reserved_corners_stay_clear() {
        let cat = catalog();
        let mut r = empty();
        // The trophy board's wall.
        assert_eq!(
            r.place(cat, "old_map", 4, 12, 0, LOTS),
            Err(PlaceError::Reserved)
        );
        // Floor pieces may stand in front of the board.
        r.place(cat, "potted_fern", 4, 0, 0, LOTS).unwrap();
        // The door's corner.
        assert_eq!(
            r.place(cat, "pine_bench", DOOR_X0 - 2, 0, 0, LOTS),
            Err(PlaceError::Reserved)
        );
        assert_eq!(
            r.place(cat, "old_map", 80, 4, 0, LOTS),
            Err(PlaceError::Reserved)
        );
        // High above the door is wall again.
        r.place(cat, "old_map", 80, 14, 0, LOTS).unwrap();
        assert_eq!(
            r.place(cat, "old_map", GRID_W - 2, 14, 0, LOTS),
            Err(PlaceError::OutOfRoom)
        );
    }

    #[test]
    fn the_budget_caps_points_pieces_lights_and_singletons() {
        let cat = catalog();
        let mut r = empty();
        // Lights: at most MAX_LIGHTS.
        let mut x = 18;
        for _ in 0..MAX_LIGHTS {
            r.place(cat, "candle_pair", x, 0, 0, LOTS * 2).unwrap();
            x += 2;
        }
        assert_eq!(
            r.place(cat, "candle_pair", x, 0, 0, LOTS * 2),
            Err(PlaceError::TooManyLights)
        );
        // One music box.
        r.place(cat, "music_box", x, 0, 0, LOTS).unwrap();
        x += 2;
        assert_eq!(
            r.place(cat, "music_box", x, 0, 0, LOTS),
            Err(PlaceError::Limit(Func::MusicBox))
        );
        // Points: fill with stools (1 point each) until the budget or the piece cap stops it.
        let mut err = None;
        for _ in 0..200 {
            if x + 2 > DOOR_X0 {
                break;
            }
            match r.place(cat, "plain_stool", x, 0, 0, 999) {
                Ok(_) => x += 2,
                Err(e) => {
                    err = Some(e);
                    break;
                }
            }
        }
        // The floor runs out first here; the wall takes more until the budget says no.
        let mut y = 4;
        let mut wx = 20;
        loop {
            match r.place(cat, "portrait_frame", wx, y, 0, 999) {
                Ok(_) => {}
                Err(e) => {
                    err = Some(e);
                    if !matches!(e, PlaceError::Overlap(_) | PlaceError::OutOfRoom) {
                        break;
                    }
                }
            }
            wx += 2;
            if wx + 2 > DOOR_X0 {
                wx = 20;
                y += 3;
                if y + 3 >= GRID_H {
                    break;
                }
            }
        }
        assert!(
            matches!(
                err,
                Some(PlaceError::OverBudget | PlaceError::TooManyPieces)
            ),
            "{err:?}"
        );
        assert!(r.budget_used(cat) <= BUDGET);
        assert!(r.items.len() <= MAX_PIECES);
    }

    #[test]
    fn ownership_limits_how_many_of_a_piece_go_up() {
        let cat = catalog();
        let mut r = empty();
        r.place(cat, "plain_stool", 20, 0, 0, 1).unwrap();
        assert_eq!(
            r.place(cat, "plain_stool", 30, 0, 0, 1),
            Err(PlaceError::NotOwned)
        );
        assert_eq!(
            r.place(cat, "no_such_piece", 30, 0, 0, 1),
            Err(PlaceError::Unknown)
        );
    }

    #[test]
    fn sanitize_drops_what_breaks_the_rules() {
        let cat = catalog();
        let mut r = empty();
        r.items = vec![
            Placed::new("oak_table", 20, 0),
            Placed::new("oak_table", 22, 0),   // overlaps
            Placed::new("candle_pair", 60, 5), // floating
            Placed::new("gone_piece", 30, 0),  // unknown
            Placed::new("old_map", 4, 12),     // the trophy board
            Placed::new("plain_stool", 40, 0), // not owned
        ];
        r.wall = 200;
        let dropped = r.sanitize(cat, |k| usize::from(k != "plain_stool") * 5);
        assert_eq!(dropped, 5);
        assert_eq!(r.items, vec![Placed::new("oak_table", 20, 0)]);
        assert_eq!(usize::from(r.wall), cat.walls.len() - 1);
    }
}
