//! Whose turn it is in the middle of the screen. A boss's or a named piece's title, the name of the
//! area and the news of quests are three labels of their own, in about the same place: one shows
//! at a time, in the order they came. Engine-free; `nodes/banners.rs` has the one queue.

use std::collections::VecDeque;

/// Who draws a banner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Bosses, victories, named gear, the giant, a darker world (`nodes/boss_hud.rs`).
    Title,
    /// The name of the area (`game/travel.rs`).
    Area,
    /// "New quest", "Quest complete" (`nodes/quest_hud.rs`).
    Quest,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Banner {
    pub place: Place,
    pub title: String,
    pub sub: String,
    pub secs: f32,
    /// It was up already, and had to step back.
    pub again: bool,
}

/// What a place has to do now.
#[derive(Debug, Clone, PartialEq)]
pub enum Turn {
    /// Nothing of it shows.
    Off,
    /// This one comes up.
    New(Banner),
    /// It stays, this opaque.
    Stays(f32),
}

#[derive(Debug, Default)]
pub struct Turns {
    up: Option<Banner>,
    waiting: VecDeque<Banner>,
    /// Places whose layer is hidden: what they have to say waits, and holds up nobody.
    hidden: [bool; 3],
}

impl Turns {
    /// `short`: how long the one that is up may still stay now that another waits.
    pub fn say(&mut self, b: Banner, short: f32) {
        if b.place == Place::Area {
            // (We are somewhere else by now.)
            self.forget(Place::Area);
        }
        if let Some(up) = &mut self.up {
            up.secs = up.secs.min(short);
        }
        self.waiting.push_back(b);
    }

    /// Drops what `place` shows and still wants to show.
    pub fn forget(&mut self, place: Place) {
        self.waiting.retain(|b| b.place != place);
        self.up.take_if(|b| b.place == place);
    }

    /// One tick of `place`.
    pub fn step(&mut self, place: Place, dt: f32, visible: bool, short: f32) -> Turn {
        self.hidden[place as usize] = !visible;
        if self.up.as_ref().is_some_and(|b| b.place == place) {
            let mut b = self.up.take().expect("just seen");
            if !visible {
                b.secs = b.secs.max(short);
                b.again = true;
                self.waiting.push_front(b);
                return Turn::Off;
            }
            b.secs -= dt;
            if b.secs > 0.0 {
                let a = b.secs.min(1.0);
                self.up = Some(b);
                return Turn::Stays(a);
            }
        }
        if self.up.is_some() {
            return Turn::Off;
        }
        let next = (self.waiting.iter()).position(|b| !self.hidden[b.place as usize]);
        let Some(i) = next.filter(|i| self.waiting[*i].place == place) else {
            return Turn::Off;
        };
        let mut b = self.waiting.remove(i).expect("found");
        if !self.waiting.is_empty() {
            b.secs = b.secs.min(short);
        }
        self.up = Some(b.clone());
        Turn::New(b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Place; 3] = [Place::Title, Place::Area, Place::Quest];
    const DT: f32 = 1.0 / 60.0;
    const SHORT: f32 = 2.2;

    fn banner(place: Place, title: &str) -> Banner {
        Banner {
            place,
            title: title.to_owned(),
            sub: String::new(),
            secs: 3.0,
            again: false,
        }
    }

    /// Runs until nothing is left: what came up, in order. Never two places at once.
    fn run(t: &mut Turns, hidden: Option<Place>, secs: f32) -> Vec<String> {
        let mut seen = Vec::new();
        for _ in 0..(secs / DT) as usize {
            let mut up = 0;
            for p in ALL {
                match t.step(p, DT, hidden != Some(p), SHORT) {
                    Turn::Off => {}
                    Turn::Stays(_) => up += 1,
                    Turn::New(b) => {
                        up += 1;
                        seen.push(b.title);
                    }
                }
            }
            assert!(up <= 1, "{up} banners over each other: {seen:?}");
        }
        seen
    }

    /// The name of a piece that had just dropped lay over the name of the area we went to.
    #[test]
    fn every_two_wait_for_each_other() {
        for a in ALL {
            for b in ALL {
                for gap in [0.0, 0.5, 2.9] {
                    let mut t = Turns::default();
                    t.say(banner(a, "first"), SHORT);
                    let mut seen = run(&mut t, None, gap);
                    t.say(banner(b, "second"), SHORT);
                    seen.extend(run(&mut t, None, 8.0));
                    // (Only an area's name gives way to the next one's.)
                    let gone = gap == 0.0 && (a, b) == (Place::Area, Place::Area);
                    let want = if gone {
                        vec!["second"]
                    } else {
                        vec!["first", "second"]
                    };
                    assert_eq!(seen, want, "{a:?}, {b:?} after {gap} s");
                }
            }
        }
    }

    #[test]
    fn the_first_is_cut_short_and_a_hidden_one_holds_up_nobody() {
        let mut t = Turns::default();
        for p in [Place::Title, Place::Title, Place::Area, Place::Quest] {
            t.say(banner(p, "x"), SHORT);
        }
        assert_eq!(run(&mut t, None, 3.0 * SHORT + 0.2).len(), 4);
        // A quest's is up when a menu hides it: the title comes meanwhile, and it is back after.
        let mut t = Turns::default();
        t.say(banner(Place::Quest, "quest"), SHORT);
        assert_eq!(run(&mut t, None, 1.0), ["quest"]);
        t.say(banner(Place::Title, "title"), SHORT);
        assert_eq!(run(&mut t, Some(Place::Quest), 6.0), ["title"]);
        assert_eq!(run(&mut t, None, 6.0), ["quest"]);
    }
}
