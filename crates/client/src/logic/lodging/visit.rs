//! Whose doors the hub door lists besides those of the players who are here: the players a kept
//! world knows who are away and have a room.

use std::collections::BTreeSet;

use coop_protocol::{KnownPlayer, PublicId};

use super::guest::sanitize_name;

/// Doors of absent players shown at first, and more with each *Show more*.
pub const PAGE: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Away {
    pub who: PublicId,
    pub name: String,
    /// Unix seconds.
    pub last_seen: u64,
}

/// The first `show` of the players who are away and have a room, the one last here first, and
/// how many more there are. `here`: who is in the world right now (the world page may be older).
pub fn away(
    known: &[KnownPlayer],
    here: &BTreeSet<PublicId>,
    me: PublicId,
    show: usize,
) -> (Vec<Away>, usize) {
    let mut out: Vec<Away> = known
        .iter()
        .filter(|p| p.lodging && !p.who.is_none() && p.who != me && !here.contains(&p.who))
        .map(|p| Away {
            who: p.who,
            name: sanitize_name(&p.name),
            last_seen: p.last_seen,
        })
        .collect();
    out.sort_by(|a, b| {
        b.last_seen
            .cmp(&a.last_seen)
            .then_with(|| a.name.cmp(&b.name))
            .then(a.who.cmp(&b.who))
    });
    let more = out.len().saturating_sub(show);
    out.truncate(show);
    (out, more)
}

/// "today", "3 days ago"...
pub fn last_here(today: u32, last_seen: u64) -> String {
    match today.saturating_sub(crate::logic::shop::day_number(last_seen)) {
        0 => "today".to_owned(),
        1 => "yesterday".to_owned(),
        d @ 2..=20 => format!("{d} days ago"),
        d @ 21..=89 => format!("{} weeks ago", d / 7),
        d => format!("{} months ago", d / 30),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(who: u64, last_seen: u64, lodging: bool) -> KnownPlayer {
        KnownPlayer {
            who: PublicId(who),
            name: format!("P{who}"),
            last_seen,
            lodging,
            ..Default::default()
        }
    }

    #[test]
    fn lists_who_is_away_and_has_a_room_newest_first() {
        let mut all: Vec<_> = (1..=256).map(|i| known(i, i * 10, i != 200)).collect();
        all.push(known(0, 9999, true));
        let here = BTreeSet::from([PublicId(255)]);
        let (page, more) = away(&all, &here, PublicId(256), PAGE);
        // Not me (256), not who is here (255), not who has no room (200), nobody nameless (0).
        assert_eq!(page.len() + more, 253);
        assert_eq!(page.len(), PAGE);
        let first: Vec<u64> = page.iter().take(3).map(|a| a.who.0).collect();
        assert_eq!(first, [254, 253, 252]);
        assert_eq!(away(&all, &here, PublicId(256), 999).1, 0);
    }

    #[test]
    fn names_are_cleaned() {
        let mut p = known(1, 1, true);
        p.name = "A\u{202e}nn\n".into();
        let (page, _) = away(&[p], &BTreeSet::new(), PublicId(9), 1);
        assert_eq!(page[0].name, "Ann");
    }

    #[test]
    fn when_they_were_last_here() {
        let at = |d: u64| d * 86_400 + 5;
        assert_eq!(last_here(100, at(100)), "today");
        assert_eq!(last_here(100, at(101)), "today", "a clock ahead");
        assert_eq!(last_here(100, at(99)), "yesterday");
        assert_eq!(last_here(100, at(90)), "10 days ago");
        assert_eq!(last_here(100, at(72)), "4 weeks ago");
        assert_eq!(last_here(400, at(100)), "10 months ago");
    }
}
