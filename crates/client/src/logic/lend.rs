//! Lending out a part of something for a while, so that both can be used at once: the character
//! while the account changes with it, the quests while they look at the character.

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

/// Runs `f` with `part` taken out of `owner`, and puts it back **whatever happens**. A bare
/// `mem::take` leaves an empty one behind when `f` panics; the game goes on after a panic
/// (`nodes/game/broken.rs`), and would save a blank character over the real one.
pub fn lend<O, T: Default, R>(
    owner: &mut O,
    part: fn(&mut O) -> &mut T,
    f: impl FnOnce(&mut O, &mut T) -> R,
) -> R {
    let mut lent = std::mem::take(part(owner));
    let r = catch_unwind(AssertUnwindSafe(|| f(owner, &mut lent)));
    *part(owner) = lent;
    r.unwrap_or_else(|why| resume_unwind(why))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_lent_comes_back_also_after_a_panic() {
        let mut o = (vec![1, 2], 0);
        let n = lend(
            &mut o,
            |o| &mut o.0,
            |o, v| {
                assert!(o.0.is_empty());
                o.1 = 7;
                v.push(3);
                v.len()
            },
        );
        assert_eq!((n, &o), (3, &(vec![1, 2, 3], 7)));
        let r = catch_unwind(AssertUnwindSafe(|| {
            lend(&mut o, |o| &mut o.0, |_, _| panic!("on purpose"))
        }));
        assert!(r.is_err());
        assert_eq!(o, (vec![1, 2, 3], 7));
    }

    /// Nothing the save is made of is taken out by hand any more.
    #[test]
    fn the_character_is_only_lent() {
        fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            for e in std::fs::read_dir(dir).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    sources(&p, out);
                } else if p.extension().is_some_and(|x| x == "rs") {
                    out.push(p);
                }
            }
        }
        let mut files = Vec::new();
        sources(
            &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/nodes"),
            &mut files,
        );
        assert!(files.len() > 50);
        for f in files {
            // (The tests' own, and a new character on its way into the game.)
            if ["cosmetics_test.rs", "creator.rs", "ui_tour.rs"]
                .iter()
                .any(|n| f.ends_with(n))
            {
                continue;
            }
            let text = std::fs::read_to_string(&f).unwrap();
            assert!(
                !text.contains("mem::take(&mut self.character"),
                "{}: use `logic::lend`",
                f.display()
            );
        }
    }
}
