//! The duels of a zone as everybody in it knows them, from what the fighters say: whom foes leave
//! alone, whose light a nameplate shows, which ring is drawn, and how it ended.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use coop_protocol::{DuelMsg, DuelSnap, PlayerId};

use super::{DONE, FULL, SILENCE_SECS, Standing, Why, ring, standing};
use crate::logic::math::V2;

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
                // (Told once both have said so: one alone can claim anything.)
                if s.phase < DONE
                    && self.together(from).is_some()
                    && !self.told.contains(&s.id)
                    && remember(&mut self.begun, s.id)
                {
                    return Some(News::Began(s.foe, from));
                }
                self.result(s.id)
            }
            DuelMsg::Off { id, why } => {
                let (a, b) = self.pair(*id)?;
                if from != a && from != b {
                    return None;
                }
                for who in [a, b] {
                    if self.said.get(&who).is_some_and(|x| x.snap.id == *id) {
                        self.said.remove(&who);
                    }
                }
                remember(&mut self.told, *id).then(|| News::Off(a, b, Why::from_num(*why)))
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

    /// Whom `who` is in a duel with, by the word of both.
    fn together(&self, who: PlayerId) -> Option<PlayerId> {
        let mine = &self.said.get(&who)?.snap;
        let theirs = &self.said.get(&mine.foe)?.snap;
        (theirs.foe == who && theirs.id == mine.id).then_some(mine.foe)
    }

    /// The two of duel `id`: those who name each other before one who names somebody.
    fn pair(&self, id: u32) -> Option<(PlayerId, PlayerId)> {
        let all = || self.said.iter().filter(|(_, x)| x.snap.id == id);
        let (who, x) = all()
            .find(|(who, _)| self.together(**who).is_some())
            .or_else(|| all().next())?;
        Some((*who, x.snap.foe))
    }

    fn result(&mut self, id: u32) -> Option<News> {
        let (a, b) = self.pair(id)?;
        let (sa, sb) = (&self.said.get(&a)?.snap, &self.said.get(&b)?.snap);
        if sb.id != id || sb.foe != a {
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

    /// `who` is in a duel now, by the word of both.
    pub fn duels(&self, who: PlayerId) -> bool {
        let on = |who| self.of(who).is_some_and(|s| s.phase < DONE);
        self.together(who).is_some_and(|foe| on(who) && on(foe))
    }

    /// Foes leave `who`, at `feet`, alone: in a duel, and at its ring.
    pub fn spared(&self, who: PlayerId, feet: V2) -> bool {
        self.duels(who)
            && self
                .of(who)
                .is_some_and(|s| ring::near(&s.ring, feet, ring::FOES_KEEP))
    }

    /// Seconds `who` has left in the phase they are in, as time goes by since they said so.
    pub fn left_of(&self, who: PlayerId) -> f32 {
        self.said
            .get(&who)
            .map_or(0.0, |x| (x.snap.left - x.age).max(0.0))
    }

    pub fn any(&self) -> bool {
        !self.said.is_empty()
    }

    /// The snapshot of a fighter.
    pub fn of(&self, who: PlayerId) -> Option<&DuelSnap> {
        self.said.get(&who).map(|x| &x.snap)
    }

    /// Every duel that both speak of, once: its first fighter with their snapshot.
    pub fn all(&self) -> impl Iterator<Item = (PlayerId, &DuelSnap)> {
        self.said.iter().filter_map(|(who, x)| {
            let foe = self.together(*who)?;
            (*who < foe).then_some((*who, &x.snap))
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
