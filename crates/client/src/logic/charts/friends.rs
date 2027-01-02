//! Charts friends have unfolded, and those they have put away since (docs/CHARTS.md#together).

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::Chart;

/// Charts remembered that nobody holds up any more.
const BEFORE: usize = 32;

/// `P`: a player's number.
#[derive(Debug, Clone)]
pub struct Friends<P> {
    /// What each of them holds up: their name, and the chart.
    now: BTreeMap<P, (String, Chart)>,
    /// What they held up before. A cache waits for whoever is still on the way, and by then its owner may
    /// well have the next chart of the hunt in hand.
    before: VecDeque<Chart>,
    /// Whose charts we look at: we took one out, and have not put it away since.
    with: BTreeSet<P>,
}

impl<P> Default for Friends<P> {
    fn default() -> Self {
        Self {
            now: BTreeMap::new(),
            before: VecDeque::new(),
            with: BTreeSet::new(),
        }
    }
}

impl<P: Ord + Copy> Friends<P> {
    /// `p` unfolds `c`.
    pub fn show(&mut self, p: P, name: String, c: Chart) {
        // (It may have been somebody else's, who has given it away.)
        self.now.retain(|o, f| *o == p || f.1.id != c.id);
        self.before.retain(|b| b.id != c.id);
        let id = c.id;
        if let Some((_, old)) = self.now.insert(p, (name, c)).filter(|o| o.1.id != id) {
            self.put_by(old);
        }
    }

    fn put_by(&mut self, c: Chart) {
        self.before.push_back(c);
        if self.before.len() > BEFORE {
            self.before.pop_front();
        }
    }

    /// We take out `p`'s chart, or put it away. Nobody's opens by itself before that; after it, every one they
    /// hold up does.
    pub fn look(&mut self, p: P, on: bool) {
        if on {
            self.with.insert(p);
        } else {
            self.with.remove(&p);
        }
    }

    pub fn looks_with(&self, p: P) -> bool {
        self.with.contains(&p)
    }

    /// Those who are not `here` any more, and the charts that are `done`.
    pub fn forget(&mut self, here: impl Fn(&P) -> bool, done: impl Fn(u32) -> bool) {
        let gone: Vec<P> = self.now.keys().copied().filter(|p| !here(p)).collect();
        for p in gone {
            if let Some((_, c)) = self.now.remove(&p) {
                self.put_by(c);
            }
        }
        self.now.retain(|_, (_, c)| !done(c.id));
        self.with.retain(here);
        self.before.retain(|c| !done(c.id));
    }

    pub fn of(&self, p: P) -> Option<&(String, Chart)> {
        self.now.get(&p)
    }

    /// Who holds up chart `id`.
    pub fn who_has(&self, id: u32) -> Option<P> {
        self.now.iter().find(|(_, f)| f.1.id == id).map(|(p, _)| *p)
    }

    /// Chart `id`, in somebody's hands or not.
    pub fn chart(&self, id: u32) -> Option<&Chart> {
        let now = self.all().map(|f| &f.1);
        now.chain(&self.before).find(|c| c.id == id)
    }

    /// What they have in hand.
    pub fn all(&self) -> impl Iterator<Item = &(String, Chart)> {
        self.now.values()
    }
}

#[cfg(test)]
mod tests {
    use super::super::Grade;
    use super::*;

    fn chart(id: u32) -> Chart {
        Chart {
            id,
            grade: Grade::Riddled,
            zone: "mossgate_walk".to_owned(),
            x: 9,
            y: 9,
            seed: 1,
            leg: 1,
            of: 3,
        }
    }

    fn known(f: &Friends<u32>) -> Vec<u32> {
        (0..100).filter(|id| f.chart(*id).is_some()).collect()
    }

    #[test]
    fn whoever_comes_late_still_knows_the_chart_of_the_cache() {
        let mut f = Friends::default();
        f.show(1, "Ada".to_owned(), chart(7));
        // (She has had her share, and holds up the next one.)
        f.show(1, "Ada".to_owned(), chart(8));
        assert_eq!(known(&f), [7, 8]);
        assert_eq!(f.who_has(8), Some(1));
        assert_eq!((f.who_has(7), f.all().count()), (None, 1));
        // She drops out while it lies open.
        f.forget(|_| false, |_| false);
        assert_eq!((known(&f), f.all().count()), (vec![7, 8], 0));
        // Ours is had.
        f.forget(|_| true, |id| id == 7);
        assert_eq!(known(&f), [8]);
    }

    #[test]
    fn a_strangers_chart_stays_folded_until_one_has_taken_one_out() {
        let mut f = Friends::default();
        f.show(1, "Ada".to_owned(), chart(7));
        f.show(2, "Bryn".to_owned(), chart(8));
        assert!(!f.looks_with(1) && !f.looks_with(2));
        f.look(1, true);
        // (Had, and she goes on to the next.)
        f.forget(|_| true, |id| id == 7);
        f.show(1, "Ada".to_owned(), chart(9));
        assert!(f.looks_with(1) && !f.looks_with(2));
        f.look(1, false);
        assert!(!f.looks_with(1));
        f.look(1, true);
        f.forget(|_| false, |_| false);
        assert!(!f.looks_with(1));
    }

    #[test]
    fn nobody_fills_our_memory_with_charts() {
        let mut f = Friends::default();
        for id in 0..10_000 {
            f.show(1, "Ada".to_owned(), chart(id));
        }
        assert!(f.before.len() <= BEFORE);
        assert_eq!(f.who_has(9_999), Some(1));
    }

    #[test]
    fn a_chart_that_changes_hands_is_its_new_owners() {
        let mut f = Friends::default();
        f.show(1, "Ada".to_owned(), chart(7));
        f.show(2, "Bryn".to_owned(), chart(7));
        assert_eq!(f.who_has(7), Some(2));
        assert!(f.of(1).is_none());
    }
}
