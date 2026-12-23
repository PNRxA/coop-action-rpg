//! The on-screen keyboard (`nodes/osk.rs`), engine-free: its keys, the choice, the text.

/// Letters and digits; what an address needs is on the first page.
const LETTERS: [&str; 4] = ["1234567890", "qwertyuiop", "asdfghjkl-", "zxcvbnm.:/"];
/// Everything else the fonts have.
const SYMBOLS: [&str; 4] = ["1234567890", "!?,;'\"()&@", "#$%^*+=_~|", "<>[]{}\\`:/"];
/// Keys in each row of characters.
pub const COLS: usize = 10;
/// Rows of characters; the row of the other keys comes below them.
pub const ROWS: usize = 4;

/// One key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cell {
    Char(char),
    Shift,
    Page,
    Left,
    Right,
    Space,
    Delete,
    Done,
    Cancel,
}

/// The bottom row, with how many columns each key is wide.
pub const TOOLS: [(Cell, usize); 8] = [
    (Cell::Shift, 1),
    (Cell::Page, 1),
    (Cell::Left, 1),
    (Cell::Right, 1),
    (Cell::Space, 2),
    (Cell::Delete, 1),
    (Cell::Done, 1),
    (Cell::Cancel, 2),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Shift {
    #[default]
    Off,
    /// The next letter only.
    Once,
    Lock,
}

/// How it ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// Keep the text.
    Done,
    /// Back to the old one.
    Cancel,
}

/// The keyboard while it is open.
#[derive(Debug, Clone)]
pub struct Osk {
    text: Vec<char>,
    caret: usize,
    /// Most characters (0: no limit).
    max: usize,
    symbols: bool,
    shift: Shift,
    row: usize,
    /// Column of characters, also in the bottom row.
    col: usize,
}

impl Osk {
    /// `max` as `LineEdit` has it: 0 means no limit.
    pub fn new(text: &str, max: usize) -> Self {
        let text: Vec<char> = text.chars().collect();
        Self {
            caret: text.len(),
            text,
            max,
            symbols: false,
            shift: Shift::Off,
            // (On "g", in the middle.)
            row: 2,
            col: 4,
        }
    }

    pub fn text(&self) -> String {
        self.text.iter().collect()
    }

    /// In characters.
    pub fn caret(&self) -> usize {
        self.caret
    }

    pub fn full(&self) -> bool {
        self.max > 0 && self.text.len() >= self.max
    }

    pub fn shift(&self) -> Shift {
        self.shift
    }

    pub fn symbols(&self) -> bool {
        self.symbols
    }

    /// The character key at `row`, `col`, as it would be typed now.
    pub fn char_at(&self, row: usize, col: usize) -> char {
        let page = if self.symbols { SYMBOLS } else { LETTERS };
        let c = char::from(page[row].as_bytes()[col]);
        if self.shift == Shift::Off {
            c
        } else {
            c.to_ascii_uppercase()
        }
    }

    /// The bottom row's key over `col`.
    fn tool(col: usize) -> usize {
        let mut end = 0;
        TOOLS
            .iter()
            .position(|(_, w)| {
                end += w;
                col < end
            })
            .unwrap_or(TOOLS.len() - 1)
    }

    /// The chosen key.
    pub fn chosen(&self) -> Cell {
        if self.row < ROWS {
            Cell::Char(self.char_at(self.row, self.col))
        } else {
            TOOLS[Self::tool(self.col)].0
        }
    }

    /// Row and key of the choice: a column of characters, or a place in [`TOOLS`].
    pub fn place(&self) -> (usize, usize) {
        if self.row < ROWS {
            (self.row, self.col)
        } else {
            (ROWS, Self::tool(self.col))
        }
    }

    /// Moves the choice, around the edges.
    pub fn step(&mut self, dx: i32, dy: i32) {
        self.row = (self.row as i32 + dy).rem_euclid(ROWS as i32 + 1) as usize;
        if dx == 0 {
            return;
        }
        if self.row < ROWS {
            self.col = (self.col as i32 + dx).rem_euclid(COLS as i32) as usize;
        } else {
            let n = (Self::tool(self.col) as i32 + dx).rem_euclid(TOOLS.len() as i32) as usize;
            self.col = TOOLS[..n].iter().map(|(_, w)| w).sum();
        }
    }

    /// Types `c`: printable ASCII, as far as there is room.
    pub fn put(&mut self, c: char) -> bool {
        if self.full() || !(c.is_ascii_graphic() || c == ' ') {
            return false;
        }
        self.text.insert(self.caret, c);
        self.caret += 1;
        true
    }

    /// Presses a key. False if it could not do anything.
    pub fn press(&mut self, c: Cell) -> (bool, Option<End>) {
        let did = match c {
            Cell::Char(c) => {
                let ok = self.put(c);
                if self.shift == Shift::Once {
                    self.shift = Shift::Off;
                }
                ok
            }
            Cell::Space => self.put(' '),
            Cell::Shift => {
                self.shift = match self.shift {
                    Shift::Off => Shift::Once,
                    Shift::Once => Shift::Lock,
                    Shift::Lock => Shift::Off,
                };
                true
            }
            Cell::Page => {
                self.symbols = !self.symbols;
                true
            }
            Cell::Left => {
                let ok = self.caret > 0;
                self.caret -= usize::from(ok);
                ok
            }
            Cell::Right => {
                let ok = self.caret < self.text.len();
                self.caret += usize::from(ok);
                ok
            }
            Cell::Delete => {
                let ok = self.caret > 0;
                if ok {
                    self.caret -= 1;
                    self.text.remove(self.caret);
                }
                ok
            }
            Cell::Done => return (true, Some(End::Done)),
            Cell::Cancel => return (true, Some(End::Cancel)),
        };
        (did, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_character_there_is_has_one_key() {
        assert_eq!(TOOLS.iter().map(|(_, w)| w).sum::<usize>(), COLS);
        let mut have = std::collections::HashSet::from([' ']);
        for (symbols, shift) in [(false, false), (false, true), (true, false)] {
            let mut k = Osk::new("", 0);
            if symbols {
                k.press(Cell::Page);
            }
            if shift {
                k.press(Cell::Shift);
            }
            for r in 0..ROWS {
                have.extend((0..COLS).map(|c| k.char_at(r, c)));
            }
        }
        for c in ' '..='~' {
            assert!(have.contains(&c), "no key for {c:?}");
        }
    }

    #[test]
    fn a_name_by_the_pad_alone() {
        let mut k = Osk::new("", 5);
        assert_eq!(k.chosen(), Cell::Char('g'));
        k.press(Cell::Shift);
        k.press(k.chosen());
        assert_eq!((k.text().as_str(), k.shift()), ("G", Shift::Off));
        k.step(-1, 0);
        k.step(-1, 0);
        k.press(k.chosen());
        k.step(0, -1);
        k.press(k.chosen());
        assert_eq!(k.text(), "Gde");
        k.press(Cell::Left);
        k.press(Cell::Left);
        k.press(Cell::Delete);
        assert_eq!((k.text().as_str(), k.caret()), ("de", 0));
        assert!(!k.press(Cell::Delete).0 && !k.press(Cell::Left).0);
        for _ in 0..3 {
            assert!(k.press(Cell::Char('x')).0);
        }
        assert!(k.full() && !k.press(Cell::Space).0);
        assert_eq!(k.text(), "xxxde");
        assert!(!Osk::new("", 0).put('é'));
        assert_eq!(k.press(Cell::Done).1, Some(End::Done));
        assert_eq!(k.press(Cell::Cancel).1, Some(End::Cancel));
    }

    #[test]
    fn the_choice_reaches_every_key_and_wraps() {
        let mut k = Osk::new("", 0);
        // Down to the bottom row and once around it.
        k.step(0, 2);
        let mut seen = Vec::new();
        for _ in 0..TOOLS.len() {
            seen.push(k.chosen());
            k.step(1, 0);
        }
        assert_eq!(seen[0], k.chosen());
        for (c, _) in TOOLS {
            assert!(seen.contains(&c), "{c:?}");
        }
        k.step(0, 1);
        assert_eq!(k.place().0, 0);
        k.step(0, -1);
        assert_eq!(k.place().0, ROWS);
    }

    #[test]
    fn shift_goes_once_then_stays() {
        let mut k = Osk::new("", 0);
        k.press(Cell::Shift);
        k.press(Cell::Shift);
        for _ in 0..2 {
            k.press(k.chosen());
        }
        assert_eq!((k.text().as_str(), k.shift()), ("GG", Shift::Lock));
        k.press(Cell::Shift);
        k.press(k.chosen());
        assert_eq!(k.text(), "GGg");
    }
}
