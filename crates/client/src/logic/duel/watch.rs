//! The duels of a zone as everybody in it knows them, from what the fighters say: whom foes leave
//! alone, whose light a nameplate shows, which ring is drawn, and how it ended.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use coop_protocol::{DuelMsg, DuelSnap, PlayerId};

use super::{DONE, FULL, SILENCE_SECS, Standing, Why, standing};

/// A fighter's last word is forgotten after this long without another.
const FORGET: f32 = SILENCE_SECS + 2.0;
/// A duel that is over stays in view this long.
const LINGER: f32 = 2.5;

#[derive(Debug, Clone, PartialEq)]
struct Said {
    snap: DuelSnap,
    age: f32,
}

/// What watchers read in the feed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum News {
    Began(PlayerId, PlayerId),
    /// The winner, the loser, rounds of either, and whether the loser gave up.
    Won {
        by: PlayerId,
        over: PlayerId,
        score: (u8, u8),
        gave_up: bool,
    },
    Drawn(PlayerId, PlayerId),
    Off(PlayerId, PlayerId, Why),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Board {
    said: BTreeMap<PlayerId, Said>,
    /// Duels whose end was told.
    told: Vec<u32>,
    begun: Vec<u32>,
}

fn remember(list: &mut Vec<u32>, id: u32) -> bool {
    if list.contains(&id) {
        return false;
    }
    if list.len() >= 32 {
        list.remove(0);
    }
    list.push(id);
    true
}

impl Board {
    /// `from` says something to the zone (ours is put in the same way).
    pub fn on_msg(&mut self, from: PlayerId, msg: &DuelMsg) -> Option<News> {
        match msg {
            DuelMsg::State(s) => {
                if s.foe == from {
                    return None;
                }
                let new = self.said.get(&from).is_none_or(|x| x.snap.id != s.id);
                if s.phase >= DONE && new && self.pair(s.id).is_none() {
                    // (We came after it was over.)
                    return None;
                }
                self.said.insert(
                    from,
                    Said {
                        snap: s.clone(),
                        age: 0.0,
                    },
                );
                if s.phase < DONE && !self.told.contains(&s.id) && remember(&mut self.begun, s.id) {
                    return Some(News::Began(from, s.foe));
                }
                self.result(s.id)
            }
            DuelMsg::Off { id, why } => {
                let (a, b) = self.pair(*id)?;
                self.said.retain(|_, x| x.snap.id != *id);
                remember(&mut self.told, *id)
                    .then(|| News::Off(a, b, Why::from_num(*why)))
            }
            DuelMsg::Met { id, light, .. } => {
                if let Some(x) = self.said.get_mut(&from)
                    && x.snap.id == *id
                {
                    x.snap.light = (*light).min(FULL);
                    x.age = 0.0;
                }
                None
            }
            _ => None,
        }
    }

    fn pair(&self, id: u32) -> Option<(PlayerId, PlayerId)> {
        let (who, x) = self.said.iter().find(|(_, x)| x.snap.id == id)?;
        Some((*who, x.snap.foe))
    }

    fn result(&mut self, id: u32) -> Option<News> {
        let (a, b) = self.pair(id)?;
        let (sa, sb) = (&self.said.get(&a)?.snap, &self.said.get(&b)?.snap);
        if sb.id != id {
            return None;
        }
        let st = standing(sa.rules.best_of, &sa.ends, &sb.ends);
        let won = |by, over, x, y, gave_up| News::Won {
            by,
            over,
            score: (x, y),
            gave_up,
        };
        let news = if sa.gave_up {
            won(b, a, st.theirs, st.mine, true)
        } else if sb.gave_up {
            won(a, b, st.mine, st.theirs, true)
        } else {
            match st.over? {
                Ordering::Greater => won(a, b, st.mine, st.theirs, false),
                Ordering::Less => won(b, a, st.theirs, st.mine, false),
                Ordering::Equal => News::Drawn(a, b),
            }
        };
        remember(&mut self.told, id).then_some(news)
    }

    /// `who` left the zone (`gone`: the world too).
    pub fn left(&mut self, who: PlayerId, gone: bool) -> Option<News> {
        let id = self.said.get(&who).map(|x| x.snap.id).or_else(|| {
            let mut all = self.said.values();
            all.find(|x| x.snap.foe == who).map(|x| x.snap.id)
        })?;
        let (a, b) = self.pair(id)?;
        let over = self.score(id).and_then(|s| s.over);
        if gone {
            self.said.retain(|_, x| x.snap.id != id);
        } else {
            self.said.remove(&who);
        }
        if over.is_some() || !gone || !remember(&mut self.told, id) {
            return None;
        }
        Some(News::Off(a, b, Why::Gone))
    }

    pub fn tick(&mut self, dt: f32) {
        self.said.retain(|_, x| {
            x.age += dt;
            x.age < if x.snap.phase >= DONE { LINGER } else { FORGET }
        });
    }

    pub fn clear(&mut self) {
        self.said.clear();
    }

    /// `who` is in a duel now.
    pub fn duels(&self, who: PlayerId) -> bool {
        self.said.get(&who).is_some_and(|x| x.snap.phase < DONE)
            // (Their first word may still be on its way.)
            || self
                .said
                .values()
                .any(|x| x.snap.foe == who && x.snap.phase < DONE)
    }

    pub fn any(&self) -> bool {
        !self.said.is_empty()
    }

    /// The snapshot of a fighter.
    pub fn of(&self, who: PlayerId) -> Option<&DuelSnap> {
        self.said.get(&who).map(|x| &x.snap)
    }

    /// Every duel once: its two fighters, the first with their snapshot.
    pub fn all(&self) -> impl Iterator<Item = (PlayerId, &DuelSnap)> {
        self.said.iter().filter_map(|(who, x)| {
            let twin = self
                .said
                .get(&x.snap.foe)
                .is_some_and(|o| o.snap.id == x.snap.id);
            (!twin || *who < x.snap.foe).then_some((*who, &x.snap))
        })
    }

    /// Rounds won, from the first fighter of [`Self::pair`].
    fn score(&self, id: u32) -> Option<Standing> {
        let (a, b) = self.pair(id)?;
        let (sa, sb) = (self.of(a)?, self.of(b)?);
        Some(standing(sa.rules.best_of, &sa.ends, &sb.ends))
    }

    /// Rounds `who` has won and lost in the duel they are in.
    pub fn score_of(&self, who: PlayerId) -> (u8, u8) {
        let Some(s) = self.of(who) else {
            return (0, 0);
        };
        let theirs = self.of(s.foe).filter(|o| o.id == s.id);
        let st = standing(
            s.rules.best_of,
            &s.ends,
            theirs.map_or(&[], |o| &o.ends[..]),
        );
        (st.mine, st.theirs)
    }
}
