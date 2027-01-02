//! What only charts give (docs/CHARTS.md#rewards): things to wear, to stand in a room and to play, each once; and
//! the notes that were put in with them. Nothing here makes anybody stronger.

use super::{Chart, ChartBook, Grade};
use crate::logic::loot::Rng;

/// Ids as in the catalogues (`gift` of a source, a furnishing's key, a tune's id), and what it is. Append only.
pub const GIFTS: [(&str, &str); 7] = [
    ("halfpace_hat", "Halfpace's Hat (a look)"),
    ("pinned_scraps", "Nearly a Chart (a furnishing)"),
    ("half_a_pace", "Half a Pace (a tune)"),
    ("measured_coat", "Measured Coat (a look)"),
    ("short_stool", "Halfpace's Stool (a furnishing)"),
    ("bundle_of_charts", "Bundle of Charts (a look)"),
    ("somebodys_box", "Somebody's Box (a furnishing)"),
];

/// The notes, in the order they turn up.
pub const LETTERS: [(&str, &str); 8] = [
    (
        "With a spoon",
        "\"Mam's spoon. Not silver, we only said so. Keep it dry, Halfpace, and don't draw the place too well.\"",
    ),
    (
        "With a lamp key",
        "\"To be fetched Thursday.\" Under it, in brown ink: \"Thursday. Nobody. Will ask again.\"",
    ),
    (
        "With a good hat",
        "\"It's too good to wear down here. I'll want it for the wedding. If there's no wedding, have a hat.\"",
    ),
    (
        "With forty buttons",
        "\"One for each time I said I'd leave. Count them, will you? You're the only one I know who counts.\"",
    ),
    (
        "With nothing at all",
        "In brown ink: \"They paid me to hide an empty box. I walked nine hundred paces with it. I've never carried anything heavier.\"",
    ),
    (
        "With a torn chart",
        "In brown ink: \"Somebody followed one of mine and took what wasn't theirs. From now on the crosses lie. I don't like it either.\"",
    ),
    (
        "With a child's shoe",
        "In brown ink: \"Marked her against the door frame again. She's past me. She says it's the door that's shrinking. She'll make a surveyor.\"",
    ),
    (
        "With a pencil",
        "In brown ink: \"The lamps are going. Nobody's coming Thursday. Whoever you are: it was all meant to be found. Take long steps.\"",
    ),
];

/// Chance of a gift in a last cache, percent.
fn chance(g: Grade) -> u32 {
    match g {
        Grade::Plain => 15,
        Grade::Faded => 35,
        Grade::Crooked => 50,
        Grade::Torn => 65,
        Grade::Riddled => 100,
    }
}

/// What a share of `c` has besides coins and materials.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    /// A gift's place in [`GIFTS`].
    pub gift: Option<usize>,
    /// A note's place in [`LETTERS`].
    pub letter: Option<usize>,
}

/// Rolls for it, and notes it in the book: each comes once.
pub fn find(book: &mut ChartBook, c: &Chart, rng: &mut Rng) -> Found {
    let mut out = Found::default();
    if !c.last() {
        return out;
    }
    if usize::from(book.letters) < LETTERS.len() {
        out.letter = Some(usize::from(book.letters));
        book.letters += 1;
    }
    let left: Vec<usize> = (0..GIFTS.len())
        .filter(|i| !book.had.contains(GIFTS[*i].0))
        .collect();
    if !left.is_empty() && rng.chance(chance(c.grade)) {
        let i = left[rng.below(left.len() as u32) as usize];
        book.had.insert(GIFTS[i].0.to_owned());
        out.gift = Some(i);
    }
    out
}
