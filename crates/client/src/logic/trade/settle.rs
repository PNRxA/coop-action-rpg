//! Trades handed to the server, as this session follows them.
//!
//! The goods are safe without any of this: our half is in the saved journal of
//! `logic/custody.rs` until the server answers, and theirs comes as a delivery that is repeated
//! until it is saved. This only knows when a trade is *over*, so the player hears of it once.
//! Two things tell, in either order: the answer to our request, and their goods.
//!
//! | what comes | then |
//! | --- | --- |
//! | `Done`, and nothing was to come from them | over |
//! | `Done` first, or their goods first | wait for the other |
//! | `Refused` | over, our goods are back |
//! | either, for a trade from before a restart | [`News::Unknown`]: the answer alone tells |

use coop_protocol::{Goods, PublicId};

/// A trade whose half we have sent.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Settling {
    /// The trade's number, the same on both sides.
    pub id: u64,
    pub who: PublicId,
    /// The peer's raw `PlayerId` when it was agreed.
    pub peer: u32,
    pub name: String,
    pub gave: Goods,
    pub want: Goods,
    pub answered: bool,
    pub received: bool,
    /// We asked the server to call it off.
    pub calling_off: bool,
}

/// What a message from the server means for a trade.
#[derive(Debug, Clone, PartialEq)]
pub enum News {
    /// It happened, and both halves are accounted for: tell the player.
    Over(Settling),
    /// It happened; the other half of the news is still to come.
    Half,
    /// Not a trade of this session.
    Unknown,
}

/// The trades of this session that aren't over.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Settlings(Vec<Settling>);

impl Settlings {
    pub fn sent(&mut self, t: Settling) {
        self.0.push(t);
    }

    /// Who trade `id` of this session is with.
    pub fn name_of(&self, id: u64) -> Option<String> {
        self.0.iter().find(|t| t.id == id).map(|t| t.name.clone())
    }

    fn news(&mut self, i: Option<usize>, heard: impl Fn(&mut Settling)) -> News {
        let Some(i) = i else { return News::Unknown };
        let t = &mut self.0[i];
        heard(t);
        if t.answered && (t.received || t.want.is_empty()) {
            News::Over(self.0.remove(i))
        } else {
            News::Half
        }
    }

    /// The server settled trade `id`.
    pub fn on_done(&mut self, id: u64) -> News {
        let i = self.0.iter().position(|t| t.id == id);
        self.news(i, |t| t.answered = true)
    }

    /// Goods from a trade with `who` arrived. (A delivery doesn't name its trade: two trades
    /// for the same goods with the same player are as good as each other.)
    pub fn on_goods(&mut self, who: PublicId, goods: &Goods) -> News {
        let i = self
            .0
            .iter()
            .position(|t| t.who == who && !t.received && t.want == *goods);
        self.news(i, |t| t.received = true)
    }

    /// Trade `id` is off.
    pub fn on_refused(&mut self, id: u64) -> Option<Settling> {
        let i = self.0.iter().position(|t| t.id == id)?;
        Some(self.0.remove(i))
    }

    /// The unanswered trades `pick` chooses, to be called off (each once).
    pub fn call_off(&mut self, pick: impl Fn(&Settling) -> bool) -> Vec<u64> {
        let open = self.0.iter_mut().filter(|t| !t.answered && !t.calling_off);
        open.filter(|t| pick(t))
            .map(|t| {
                t.calling_off = true;
                t.id
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coins(coins: u32) -> Goods {
        Goods {
            items: Vec::new(),
            coins,
        }
    }

    fn trade(id: u64, want: u32) -> Settling {
        Settling {
            id,
            who: PublicId(4),
            peer: 2,
            want: coins(want),
            ..Default::default()
        }
    }

    fn over(n: News) -> Option<u64> {
        match n {
            News::Over(t) => Some(t.id),
            _ => None,
        }
    }

    #[test]
    fn a_trade_is_over_once_in_either_order() {
        for goods_first in [false, true] {
            let mut s = Settlings::default();
            s.sent(trade(1, 5));
            if goods_first {
                assert_eq!(s.on_goods(PublicId(4), &coins(5)), News::Half);
                assert_eq!(over(s.on_done(1)), Some(1));
            } else {
                assert_eq!(s.on_done(1), News::Half);
                assert_eq!(over(s.on_goods(PublicId(4), &coins(5))), Some(1));
            }
            assert_eq!(s.on_done(1), News::Unknown);
            assert_eq!(s.on_goods(PublicId(4), &coins(5)), News::Unknown);
        }
        // A gift from us: nothing comes back.
        let mut s = Settlings::default();
        s.sent(trade(1, 0));
        assert_eq!(over(s.on_done(1)), Some(1));
    }

    #[test]
    fn two_trades_in_a_row_with_the_same_player() {
        let mut s = Settlings::default();
        // The first one's goods wait for room in the bag; meanwhile the second goes through.
        s.sent(trade(1, 5));
        assert_eq!(s.on_done(1), News::Half);
        s.sent(trade(2, 6));
        assert_eq!(s.on_goods(PublicId(9), &coins(6)), News::Unknown, "a third");
        assert_eq!(s.on_goods(PublicId(4), &coins(6)), News::Half);
        assert_eq!(over(s.on_done(2)), Some(2));
        assert_eq!(over(s.on_goods(PublicId(4), &coins(5))), Some(1));
    }

    #[test]
    fn calling_off_is_asked_once_and_may_come_too_late() {
        let mut s = Settlings::default();
        s.sent(trade(1, 5));
        s.sent(trade(2, 6));
        assert_eq!(s.on_done(2), News::Half);
        assert!(s.call_off(|t| t.peer == 7).is_empty());
        assert_eq!(s.call_off(|t| t.peer == 2), [1], "2 has happened");
        assert!(s.call_off(|t| t.peer == 2).is_empty());
        assert_eq!(s.on_refused(1).map(|t| t.id), Some(1));
        assert_eq!(s.on_refused(1), None);
        // The server was faster.
        s.sent(trade(3, 0));
        assert_eq!(s.call_off(|t| t.id == 3), [3]);
        assert_eq!(over(s.on_done(3)), Some(3));
    }
}
