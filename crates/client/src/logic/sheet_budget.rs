//! Which of the foes' sheets the client lets go of when it has come to another zone.
//!
//! Every sheet that was shown is kept (`nodes/sheet_sprite.rs`), so that it is there at once the next time. All of
//! them together are far more than anybody needs at a time, so beyond [`BUDGET`] those go that were asked for the
//! longest ago. Never one that something still shows (a foe, what remains of it, a page of the Bestiary, a
//! projectile): textures are counted by who holds them, and ours is only one more hold on it. And none that the
//! zone we are in or one next to it needs, however many those are.

/// Bytes of the foes' sheets that stay without anybody needing them.
pub const BUDGET: u64 = 150 * 1024 * 1024;

/// A sheet we keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kept {
    pub bytes: u64,
    /// When it was last asked for (any count that goes up).
    pub asked: u64,
    /// Something besides us holds it.
    pub shown: bool,
    /// The zone we are in, or one next to it, has foes drawn from it.
    pub near: bool,
}

/// Which of `kept` go, so that what stays is at most `budget` (or all that can't go).
pub fn let_go(kept: &[Kept], budget: u64) -> Vec<usize> {
    let mut left: u64 = kept.iter().map(|k| k.bytes).sum();
    let mut free: Vec<usize> = (0..kept.len())
        .filter(|&i| !kept[i].shown && !kept[i].near)
        .collect();
    free.sort_by_key(|&i| kept[i].asked);
    let mut out = Vec::new();
    for i in free {
        if left <= budget {
            break;
        }
        left -= kept[i].bytes;
        out.push(i);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(bytes: u64, asked: u64) -> Kept {
        Kept {
            bytes,
            asked,
            shown: false,
            near: false,
        }
    }

    #[test]
    fn within_the_budget_everything_stays() {
        assert!(let_go(&[], 10).is_empty());
        assert!(let_go(&[kept(4, 1), kept(6, 2)], 10).is_empty());
    }

    #[test]
    fn the_longest_unasked_go_first_and_no_more_than_needed() {
        let k = [kept(4, 3), kept(4, 1), kept(4, 2), kept(4, 4)];
        assert_eq!(let_go(&k, 15), [1]);
        assert_eq!(let_go(&k, 8), [1, 2]);
        assert_eq!(let_go(&k, 0), [1, 2, 0, 3]);
    }

    /// A foe of somewhere else that an event brought, remains that still lie there, a page that is open.
    #[test]
    fn what_is_shown_never_goes() {
        let mut k = [kept(9, 1), kept(4, 2), kept(4, 3)];
        k[0].shown = true;
        assert_eq!(let_go(&k, 13), [1]);
        assert_eq!(let_go(&k, 0), [1, 2]);
    }

    #[test]
    fn what_is_near_stays_even_beyond_the_budget() {
        let mut k = [kept(9, 1), kept(9, 2), kept(2, 3)];
        k[0].near = true;
        k[1].near = true;
        assert_eq!(let_go(&k, 10), [2]);
    }
}
