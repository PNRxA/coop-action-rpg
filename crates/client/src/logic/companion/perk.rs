//! The one small thing each companion does for its owner. Conveniences only: nothing here touches
//! damage, health, kindle or a foe. In co-op a perk acts on what is already its owner's alone
//! (loot, harvests and chests are per player), so nothing is ever counted twice, and two players'
//! companions never add up.

use serde::Deserialize;

use super::super::math::V2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Perk {
    /// Runs to coins and drops that lie just out of reach and sends them over.
    Fetch,
    /// Chimes and looks when an unopened chest or a secret is near.
    Nose,
    /// Now and then finds one more of what you harvested.
    Forage,
    /// Its light reaches farther.
    Lamp,
    /// When you stop (or call it), it shows the way to the tracked quest.
    Guide,
}

impl Perk {
    pub const ALL: [Perk; 5] = [
        Perk::Fetch,
        Perk::Nose,
        Perk::Forage,
        Perk::Lamp,
        Perk::Guide,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Perk::Fetch => "Fetcher",
            Perk::Nose => "Treasure Nose",
            Perk::Forage => "Forager",
            Perk::Lamp => "Lamplight",
            Perk::Guide => "Wayfinder",
        }
    }

    /// One line for the Companions tab.
    pub const fn text(self) -> &'static str {
        match self {
            Perk::Fetch => "Fetches coins and drops that lie a little out of your reach.",
            Perk::Nose => "Chimes when an unopened chest or a secret is near.",
            Perk::Forage => "Now and then finds one more of what you harvest.",
            Perk::Lamp => "Its light reaches farther into dark corners.",
            Perk::Guide => "Stand still or call it, and it shows the way to your tracked quest.",
        }
    }
}

/// How far from its owner a fetcher goes (px); more when keen.
pub fn fetch_reach(keen: bool) -> f32 {
    if keen { 130.0 } else { 105.0 }
}

/// The drop a fetcher goes for: the nearest one its owner's magnet doesn't reach, on about the
/// same height, not behind something (`clear(from, to)`). `drops`: positions of the *owner's own*
/// drops that may be picked up already.
pub fn fetch_target(
    owner: V2,
    magnet: f32,
    keen: bool,
    drops: impl Iterator<Item = V2>,
    clear: impl Fn(V2, V2) -> bool,
) -> Option<usize> {
    let body = owner - V2::new(0.0, 12.0);
    drops
        .enumerate()
        .map(|(i, p)| (i, p, (p - body).length()))
        .filter(|(_, p, d)| *d > magnet && *d <= fetch_reach(keen) && (p.y - owner.y).abs() <= 44.0)
        .min_by(|a, b| a.2.total_cmp(&b.2))
        .filter(|(_, p, _)| clear(body, *p))
        .map(|(i, ..)| i)
}

/// How far a treasure nose smells (px).
pub fn nose_reach(keen: bool) -> f32 {
    if keen { 260.0 } else { 200.0 }
}
/// Seconds between two chimes about the same thing.
pub const NOSE_AGAIN: f32 = 25.0;

/// Chance (percent) that a harvest brings one more.
pub fn forage_pct(keen: bool) -> u32 {
    if keen { 12 } else { 8 }
}

/// One more of a harvest? `roll` is uniform in 0..100. The extra item is the harvester's own: it
/// is not reported to quests, bounties or a world event's shared tally.
pub fn forage_extra(keen: bool, roll: u32) -> u16 {
    u16::from(roll < forage_pct(keen))
}

/// Strength and size factor of a companion's light.
pub fn lamp_factor(perk: Option<(Perk, bool)>) -> f32 {
    match perk {
        Some((Perk::Lamp, true)) => 2.0,
        Some((Perk::Lamp, false)) => 1.7,
        _ => 1.0,
    }
}

/// Seconds its owner must stand still before a wayfinder shows the way by itself.
pub const GUIDE_AFTER: f32 = 3.0;
/// Seconds between two times it does so by itself.
pub const GUIDE_AGAIN: f32 = 20.0;

/// Where a wayfinder flies to point at `goal`: a few steps from its owner in that direction.
pub fn guide_spot(owner: V2, goal: V2) -> V2 {
    let from = owner - V2::new(0.0, 14.0);
    let d = goal - from;
    let len = d.length();
    let step = len.min(76.0);
    if len < 1.0 {
        return from;
    }
    from + d * (step / len)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fetcher_goes_for_what_the_magnet_misses() {
        let o = V2::new(0.0, 100.0);
        let see = |_: V2, _: V2| true;
        let go = |drops: &[V2], keen| fetch_target(o, 56.0, keen, drops.iter().copied(), see);
        assert_eq!(go(&[V2::new(30.0, 98.0)], false), None, "the magnet's");
        assert_eq!(go(&[V2::new(90.0, 98.0)], false), Some(0));
        assert_eq!(
            go(&[V2::new(95.0, 98.0), V2::new(-70.0, 98.0)], false),
            Some(1),
            "nearest first"
        );
        assert_eq!(go(&[V2::new(122.0, 98.0)], false), None, "too far");
        assert_eq!(
            go(&[V2::new(122.0, 98.0)], true),
            Some(0),
            "a keen one goes"
        );
        assert_eq!(go(&[V2::new(60.0, 40.0)], true), None, "another ledge");
        let wall = |_: V2, _: V2| false;
        assert_eq!(
            fetch_target(o, 56.0, true, [V2::new(90.0, 98.0)].into_iter(), wall),
            None,
            "not through walls"
        );
    }

    /// Two players, each with a fetcher, one kill: every client rolls its own drops and its
    /// companion only ever sees those, so each drop is fetched once and by its owner.
    #[test]
    fn two_fetchers_never_take_the_same_drop() {
        let (ann, bo) = (V2::new(0.0, 100.0), V2::new(20.0, 100.0));
        let mut anns = vec![V2::new(90.0, 98.0), V2::new(80.0, 98.0)];
        let mut bos = vec![V2::new(92.0, 98.0)];
        let mut got = (0, 0);
        for _ in 0..10 {
            for (o, mine, n) in [(ann, &mut anns, &mut got.0), (bo, &mut bos, &mut got.1)] {
                if let Some(i) = fetch_target(o, 56.0, false, mine.iter().copied(), |_, _| true) {
                    mine.remove(i);
                    *n += 1;
                }
            }
        }
        assert_eq!(got, (2, 1));
    }

    #[test]
    fn small_numbers_stay_small() {
        for keen in [false, true] {
            let extra: u32 = (0..100).map(|r| u32::from(forage_extra(keen, r))).sum();
            assert_eq!(extra, forage_pct(keen));
            assert!(extra <= 12);
            assert!(fetch_reach(keen) <= 130.0);
        }
        assert_eq!(lamp_factor(None), 1.0);
        assert_eq!(lamp_factor(Some((Perk::Nose, true))), 1.0);
        assert!(lamp_factor(Some((Perk::Lamp, true))) <= 2.0);
    }

    #[test]
    fn a_wayfinder_points_and_stays_close() {
        let o = V2::new(100.0, 100.0);
        let p = guide_spot(o, V2::new(900.0, 86.0));
        assert!((p.x - 176.0).abs() < 0.5 && (p.y - 86.0).abs() < 0.5);
        let near = V2::new(110.0, 86.0);
        assert!((guide_spot(o, near) - near).length() < 0.01);
        assert!(guide_spot(o, V2::new(100.0, 86.0)).x.is_finite());
    }
}
