//! Asking somebody to a duel, and being asked. One question at a time, either way; two who ask each
//! other fight by the rules of the one with the lower id, whichever question arrives first.

use coop_protocol::{DuelRules, PlayerId};

/// An unanswered request lapses after this long, longer with the options that give more time.
pub const ASK_SECS: f32 = 20.0;
/// The most those options give (300 %).
pub const MOST_TIME: f32 = 3.0;
/// Who asked waits for the slowest of friends, whose game says so when the request lapses.
pub const ASKED_SECS: f32 = ASK_SECS * MOST_TIME + 3.0;

/// Why somebody won't (`DuelMsg::Decline::why`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum No {
    /// They said no (or nothing).
    Declined,
    /// Settings: no duel requests.
    Off,
    Busy,
    /// No room for a ring where they stand.
    Room,
}

impl No {
    pub fn num(self) -> u8 {
        self as u8
    }

    pub fn from_num(n: u8) -> Self {
        match n {
            1 => No::Off,
            2 => No::Busy,
            3 => No::Room,
            _ => No::Declined,
        }
    }

    pub fn text(self, name: &str) -> String {
        match self {
            No::Declined => format!("{name} doesn't want to duel now"),
            No::Off => format!("{name} doesn't take duels just now"),
            No::Busy => format!("{name} is busy just now"),
            No::Room => "There is no room for a ring here".to_owned(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Request {
    pub id: u32,
    pub who: PlayerId,
    pub rules: DuelRules,
    pub age: f32,
    /// We asked (else we were asked).
    pub ours: bool,
}

/// The request there is, if any.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Asking(pub Option<Request>);

/// What to do about a request that came.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Came {
    /// Show it. `withdraw`: tell this player that we ask them no longer.
    Show {
        withdraw: Option<(PlayerId, u32)>,
    },
    /// We asked each other, and theirs counts: yes at once.
    Yes,
    /// We asked each other, and ours counts: their yes is on its way.
    Wait,
    No(No),
}

impl Asking {
    pub fn asked(&self) -> Option<&Request> {
        self.0.as_ref().filter(|r| r.ours)
    }

    pub fn invited(&self) -> Option<&Request> {
        self.0.as_ref().filter(|r| !r.ours)
    }

    /// We ask `who`. Returns whom we asked before and ask no longer.
    pub fn ask(&mut self, id: u32, who: PlayerId, rules: DuelRules) -> Option<(PlayerId, u32)> {
        let before = self.asked().map(|r| (r.who, r.id));
        self.0 = Some(Request {
            id,
            who,
            rules,
            age: 0.0,
            ours: true,
        });
        before
    }

    /// `from` asks us. `takes`: our setting; `busy`: a duel or a trade is on.
    pub fn came(
        &mut self,
        me: PlayerId,
        from: PlayerId,
        id: u32,
        rules: DuelRules,
        takes: bool,
        busy: bool,
    ) -> Came {
        if busy {
            return Came::No(No::Busy);
        }
        let mut withdraw = None;
        match self.0 {
            Some(r) if r.ours && r.who == from => {
                if me < from {
                    return Came::Wait;
                }
                self.take(id, from, rules);
                return Came::Yes;
            }
            // (Asked with requests turned off, one still hears the answer.)
            _ if !takes => return Came::No(No::Off),
            // Ours has waited longer than most take to answer: theirs goes first.
            Some(r) if r.ours && r.age > ASK_SECS => withdraw = Some((r.who, r.id)),
            Some(r) if r.who != from => return Came::No(No::Busy),
            _ => {}
        }
        self.take(id, from, rules);
        Came::Show { withdraw }
    }

    fn take(&mut self, id: u32, who: PlayerId, rules: DuelRules) {
        self.0 = Some(Request {
            id,
            who,
            rules: super::sane_rules(rules),
            age: 0.0,
            ours: false,
        });
    }

    /// `from` says something about request `id` of ours: whether there is one. Then it is settled.
    pub fn answered(&mut self, from: PlayerId, id: u32) -> Option<Request> {
        let r = *self.asked().filter(|r| r.who == from && r.id == id)?;
        self.0 = None;
        Some(r)
    }

    /// `from` asks no longer. True if that took the card away.
    pub fn withdrawn(&mut self, from: PlayerId, id: u32) -> bool {
        let gone = self.invited().is_some_and(|r| r.who == from && r.id == id);
        if gone {
            self.0 = None;
        }
        gone
    }

    /// `who` left. The request that is gone with them.
    pub fn left(&mut self, who: PlayerId) -> Option<Request> {
        if self.0.is_some_and(|r| r.who == who) {
            return self.0.take();
        }
        None
    }

    /// `more`: how much longer our options make a request stay (1 = as usual). Returns the request
    /// that has waited long enough.
    pub fn tick(&mut self, dt: f32, more: f32) -> Option<Request> {
        let r = self.0.as_mut()?;
        r.age += dt;
        let most = if r.ours {
            ASKED_SECS
        } else {
            ASK_SECS * more.clamp(1.0, MOST_TIME)
        };
        if r.age > most { self.0.take() } else { None }
    }
}
