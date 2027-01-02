//! Sound captions (Settings -> Access -> Sound captions): sound cues as short subtitle lines,
//! engine-free. Which sounds have one, and its words: `logic/sounds.rs`. Here: where the sound is,
//! who makes it, which lines stay when there are more than fit. `nodes::captions` shows them.

use super::math::{Rect, V2};
use super::music::Instrument;
use super::sounds::{Cap, Rank, tell_of};

/// Seconds a caption stays (times Settings -> Access -> Messages stay).
pub const SECS: f32 = 3.0;
/// Lines shown at once.
pub const MAX_LINES: usize = 3;
/// Heard this often, a line is no news.
const OFTEN: u32 = 3;
/// Closer than this (px) a sound comes from the player's own spot: no direction.
const HERE: f32 = 40.0;
/// Farther than this it is "far" (about half the view).
const FAR: f32 = 330.0;
/// Small cues farther than this are not captioned: nobody would hear them.
pub const EARSHOT: f32 = 420.0;

/// The caption of a sound event and its rank, if it has one: `all` = with captions on All,
/// `seen` = what makes it is on screen.
pub fn caption(event: &str, all: bool, seen: bool) -> Option<(&'static str, Rank)> {
    match tell_of(event)?.cap {
        Cap::Always(t, r) => Some((t, r)),
        Cap::All(t, r) if all => Some((t, r)),
        Cap::Unseen(t) if all && !seen => Some((t, Rank::Small)),
        _ => None,
    }
}

/// Where `at` is from the player: `left`, `above`, `right, far`; empty next to them.
pub fn direction(from: V2, at: V2) -> String {
    let d = at - from;
    let far = d.length();
    if far < HERE {
        return String::new();
    }
    let side = if d.x < 0.0 { "left" } else { "right" };
    // Up and down count once they are a good part of the way: platforms are never quite level.
    let steep = d.y.abs() / d.x.abs().max(1.0);
    let up = if d.y < 0.0 { "above" } else { "below" };
    let mut s = if steep > 2.0 {
        up.to_owned()
    } else if steep > 0.6 {
        format!("{up} {side}")
    } else {
        side.to_owned()
    };
    if far > FAR {
        s.push_str(", far");
    }
    s
}

/// A foe's wind-up: `The Lantern Colossus winds up: slam` for a boss, `Stonehorn: charge` for the
/// others.
pub fn wind_up(name: &str, attack: &str, boss: bool) -> String {
    let attack = attack.replace('_', " ");
    if boss {
        format!("{name} winds up: {attack}")
    } else {
        format!("{name}: {attack}")
    }
}

/// A boss's roar, by name.
pub fn roar(boss: &str) -> String {
    let bare = boss.strip_prefix("The ").unwrap_or(boss);
    format!("the {bare} roars")
}

/// Somebody else's instrument: one line when they start to play, not one a note.
#[derive(Debug, Clone, Copy, Default)]
pub struct Playing(Option<(Instrument, f64)>);

impl Playing {
    /// Silent for so long, it is a new piece.
    pub const PAUSE: f64 = 20.0;

    /// A note of theirs on `inst` at `now` (seconds). Is it news?
    pub fn note(&mut self, inst: Instrument, now: f64) -> bool {
        let news = !matches!(self.0, Some((i, t)) if i == inst && now - t < Self::PAUSE);
        self.0 = Some((inst, now));
        news
    }
}

/// `music: a whistle`.
pub fn music(inst: Instrument) -> String {
    let what = match inst {
        Instrument::Bars => "glowbars",
        Instrument::Lute => "a lute",
        Instrument::Whistle => "a whistle",
        Instrument::Fiddle => "a fiddle",
        Instrument::Bellows => "a bellowbox",
        Instrument::Drum => "a drum",
    };
    format!("music: {what}")
}

/// One line on screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Line {
    /// What it says, without brackets and direction: the same cue again joins this line.
    pub what: String,
    /// [`direction`] of the latest.
    pub from: String,
    pub rank: Rank,
    /// How often it was heard while the line was up.
    pub count: u32,
    pub left: f32,
}

impl Line {
    /// `[Stonehorn: charge, left] x2`.
    pub fn text(&self) -> String {
        let sep = if self.from.is_empty() { "" } else { ", " };
        let n = if self.count > 1 {
            format!(" x{}", self.count)
        } else {
            String::new()
        };
        format!("[{}{sep}{}]{n}", self.what, self.from)
    }
}

/// The lines on screen, oldest first.
#[derive(Debug, Clone, Default)]
pub struct Queue {
    pub lines: Vec<Line>,
}

impl Queue {
    pub const fn new() -> Self {
        Self { lines: Vec::new() }
    }

    /// A cue. The same one again counts up instead of stacking; when the lines are full the
    /// lowest rank goes, the oldest of it first, and a cue lower than all of them is not shown.
    /// Returns whether it is on screen as a line of its own that was not there before.
    pub fn push(&mut self, what: &str, from: &str, rank: Rank, secs: f32) -> bool {
        if let Some(l) = self.lines.iter_mut().find(|l| l.what == what) {
            l.count += 1;
            l.left = l.left.max(secs);
            if l.from != from {
                from.clone_into(&mut l.from);
            }
            return false;
        }
        if self.lines.len() >= MAX_LINES {
            let (i, low) = self
                .lines
                .iter()
                .enumerate()
                .min_by_key(|(_, l)| l.rank)
                .map(|(i, l)| (i, l.rank))
                .expect("full");
            if rank < low {
                return false;
            }
            self.lines.remove(i);
        }
        self.lines.push(Line {
            what: what.to_owned(),
            from: from.to_owned(),
            rank,
            count: 1,
            left: secs,
        });
        true
    }

    /// The indexes of the `n` lines that matter most, in the order they are shown. A line that
    /// keeps coming (the heartbeat at low health) has been read: it gives way to a boss.
    pub fn best(&self, n: usize) -> Vec<usize> {
        let mut i: Vec<usize> = (0..self.lines.len()).collect();
        i.sort_by_key(|i| {
            let l = &self.lines[*i];
            let rank = if l.count >= OFTEN {
                l.rank.min(Rank::Main)
            } else {
                l.rank
            };
            (std::cmp::Reverse(rank), std::cmp::Reverse(*i))
        });
        i.truncate(n);
        i.sort_unstable();
        i
    }

    pub fn tick(&mut self, dt: f32) {
        for l in &mut self.lines {
            l.left -= dt;
        }
        self.lines.retain(|l| l.left > 0.0);
    }
}

/// The band of the view nothing is written over: the fight.
pub const FIGHT: (f32, f32) = (138.0, 292.0);
/// Room kept to the view's edges.
const EDGE: f32 = 4.0;

/// How the strip gives in where the HUD leaves little room: the widest it may be (unscaled, longer
/// lines wrap) and the lines it keeps, best first.
pub const FITS: [(f32, usize); 8] = [
    (260.0, 3),
    (190.0, 3),
    (134.0, 3),
    (260.0, 2),
    (190.0, 2),
    (134.0, 2),
    (260.0, 1),
    (134.0, 1),
];

/// Where a strip of `size` (as drawn, so with the UI scale) goes: under the fight, else over it,
/// touching none of `taken` (the HUD, a dialogue, the player). It stays at `now` while that is
/// free. `None`: no room for this much.
pub fn place(size: V2, taken: &[Rect], now: Option<V2>) -> Option<V2> {
    let free = |at: &V2| {
        let r = Rect::new(at.x, at.y, size.x, size.y);
        (r.pos.y + r.size.y <= FIGHT.0 || r.pos.y >= FIGHT.1)
            && r.pos.y >= EDGE
            && r.pos.y + r.size.y <= 360.0 - EDGE
            && !taken.iter().any(|t| t.intersects(&r))
    };
    if let Some(at) = now.filter(free) {
        return Some(at);
    }
    let mid = (640.0 - size.x) / 2.0;
    // Middle first, then further and further to the sides.
    let xs = (0..64)
        .map(|i| {
            let d = 10.0 * ((i + 1) / 2) as f32;
            (mid + if i % 2 == 0 { d } else { -d }).round()
        })
        .filter(|x| *x >= EDGE && x + size.x <= 640.0 - EDGE);
    // As near to the fight as there is room: down from its lower edge, then up from its upper one.
    let low = (0..16).map(|i| FIGHT.1 + 4.0 * i as f32);
    let high = (0..32).map(|i| FIGHT.0 - size.y - 4.0 * i as f32);
    low.chain(high)
        .flat_map(|y| xs.clone().map(move |x| V2::new(x, y.floor())))
        .find(free)
}

/// The first way to give in before `fit` ([`FITS`]) that would have room now. `widths`: of the
/// lines' text, unscaled, for each number of lines kept; `line`: a line's height, unscaled.
pub fn wider(
    fit: usize,
    widths: impl Fn(usize) -> Vec<f32>,
    line: f32,
    scale: f32,
    taken: &[Rect],
) -> Option<usize> {
    (0..fit).find(|f| {
        let (widest, room) = FITS[*f];
        let w = widths(room);
        let across = w.iter().fold(0.0, |a: f32, b| a.max(*b)).min(widest);
        // (Words break where they can: one more row than the bare width needs.)
        let rows: f32 = w
            .iter()
            .map(|w| {
                if *w <= widest {
                    1.0
                } else {
                    (w / widest).ceil() + 1.0
                }
            })
            .sum();
        place(V2::new(across, rows * line) * scale, taken, None).is_some()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::audio::ev;

    #[test]
    fn important_cues_have_captions_and_noise_does_not() {
        for e in [
            ev::BOSS_ROAR,
            ev::PING_HELP,
            ev::TRIAL_BELL,
            "kilnwraith_roar",
            "false_roar",
            "tide_bell",
            ev::HOLLOW_TURN,
            ev::LIGHT_GOING,
            "poise_roar",
            ev::ARBALEST_READY,
            ev::QUIVER_EMPTY,
            ev::SHOT_HIT_SHIELD,
            ev::GLOW_BRIGHT,
            ev::GLOW_GUTTER,
            ev::COMPANION_NOSE,
            ev::FATHOM_HORN,
            ev::FATHOM_LIFT,
            ev::FATHOM_COVER,
            ev::FATHOM_LAMP_LOW,
        ] {
            assert!(caption(e, false, true).is_some(), "{e}");
        }
        // Every mini-boss's wake and every rare foe's idle sound in the roster has a caption.
        for k in &crate::logic::enemy_ai::catalog().kinds {
            for e in [&k.sounds.roar, &k.sounds.idle].into_iter().flatten() {
                if e.ends_with("_wake") {
                    let said = caption(e, false, true).unwrap();
                    let want = format!("{} wakes", k.name);
                    assert!(said.0.eq_ignore_ascii_case(&want), "{e}");
                    assert_eq!(said.1, Rank::Main);
                } else if e.ends_with("_idle") && e != ev::ENEMY_IDLE {
                    assert!(caption(e, false, false).is_some(), "{e}");
                }
            }
        }
        for e in [
            ev::FOOTSTEP,
            ev::SWING,
            ev::UI_MOVE,
            ev::BOW_LOOSE,
            ev::SHOT_HIT_FLESH,
            ev::QUIVER_REFILL,
            ev::NEEDLE_THROW,
            ev::CAST_HIT,
            ev::WISP_HUM,
            ev::SMOULDER_LIGHT,
            ev::COMPANION_CHIRP_SMALL,
            ev::COMPANION_PET,
            ev::FATHOM_SLAP,
        ] {
            assert!(caption(e, true, false).is_none(), "{e}");
        }
        // Small cues: only with All; a foe's idle noise only while it is out of sight.
        assert!(caption("hazard_vent_warning", false, true).is_none());
        assert!(caption("hazard_vent_warning", true, true).is_some());
        assert!(caption(ev::ENEMY_IDLE, true, true).is_none());
        assert!(caption(ev::ENEMY_IDLE, true, false).is_some());
    }

    #[test]
    fn directions_are_from_the_player() {
        let me = V2::new(1000.0, 500.0);
        let at = |x: f32, y: f32| direction(me, me + V2::new(x, y));
        assert_eq!(at(10.0, -5.0), "");
        assert_eq!(at(-120.0, 10.0), "left");
        assert_eq!(at(120.0, 30.0), "right");
        assert_eq!(at(20.0, -150.0), "above");
        assert_eq!(at(0.0, 150.0), "below");
        assert_eq!(at(-150.0, -140.0), "above left");
        assert_eq!(at(400.0, 0.0), "right, far");
    }

    #[test]
    fn lines_say_who_what_where_and_how_often() {
        let mut q = Queue::default();
        let what = wind_up("Stonehorn", "charge", false);
        assert!(q.push(&what, "left", Rank::Near, SECS));
        assert_eq!(q.lines[0].text(), "[Stonehorn: charge, left]");
        assert!(!q.push(&what, "right", Rank::Near, SECS));
        assert_eq!(q.lines[0].text(), "[Stonehorn: charge, right] x2");
        assert_eq!(
            wind_up("The Falselight", "ink_spit", true),
            "The Falselight winds up: ink spit"
        );
        assert_eq!(roar("Kilnwraith"), "the Kilnwraith roars");
        assert_eq!(roar("The Soughmother"), "the Soughmother roars");
        q.tick(SECS + 0.1);
        assert!(q.lines.is_empty());
    }

    #[test]
    fn somebody_playing_is_one_line() {
        use Instrument::{Drum, Whistle};
        let mut p = Playing::default();
        // Ten minutes of quick notes: one line.
        let news = (0..6000).filter(|i| p.note(Whistle, f64::from(*i) * 0.1));
        assert_eq!(news.count(), 1);
        // A rest within the piece is none, a long pause is, and so is another instrument.
        assert!(!p.note(Whistle, 600.0 + 19.0));
        assert!(p.note(Whistle, 619.0 + 20.0));
        assert!(p.note(Drum, 639.5));
        assert!(!p.note(Drum, 640.0));
        let mut q = Queue::default();
        q.push(&music(Whistle), "left", Rank::Small, SECS);
        assert_eq!(q.lines[0].text(), "[music: a whistle, left]");
        for i in Instrument::ALL {
            assert!(music(i).len() < 24, "{}", music(i));
        }
    }

    #[test]
    fn ordinary_cues_never_push_out_important_ones() {
        let mut q = Queue::default();
        q.push("low health", "", Rank::Vital, SECS);
        q.push("a boss roars", "", Rank::Main, SECS);
        q.push("a chest opens", "", Rank::Small, SECS);
        // Ordinary foes take the small line, one after the other, and nothing else.
        for i in 0..20 {
            q.push(&format!("foe {i}"), "left", Rank::Near, SECS);
            assert_eq!(q.lines.len(), MAX_LINES);
        }
        let whats: Vec<&str> = q.lines.iter().map(|l| l.what.as_str()).collect();
        assert_eq!(whats, ["low health", "a boss roars", "foe 19"]);
        assert!(!q.push("steam blows", "", Rank::Small, SECS));
        assert!(q.push("Odessa calls for help", "", Rank::Vital, SECS));
        assert!(q.lines.iter().all(|l| l.rank >= Rank::Main));
    }

    #[test]
    fn a_heartbeat_does_not_hide_a_boss_for_long() {
        let mut q = Queue::default();
        q.push("heartbeat: low health", "", Rank::Vital, SECS);
        q.push("Colossus winds up: slam", "left", Rank::Main, SECS);
        assert_eq!(q.best(1), [0], "news first");
        for _ in 0..3 {
            q.push("heartbeat: low health", "", Rank::Vital, SECS);
        }
        assert_eq!(q.best(1), [1]);
        assert_eq!(q.best(2), [0, 1]);
        // Smaller cues still wait behind it.
        q.lines.remove(1);
        q.push("a chest opens", "", Rank::Small, SECS);
        assert_eq!(q.best(1), [0]);
    }

    #[test]
    fn the_strip_grows_again_when_there_is_room() {
        let lines = [250.0, 150.0, 240.0];
        let widths = |n: usize| lines[..n].to_vec();
        let last = FITS.len() - 1;
        assert_eq!(wider(last, widths, 14.0, 1.0, &[]), Some(0));
        let all = Rect::new(0.0, 0.0, 640.0, 360.0);
        assert_eq!(wider(last, widths, 14.0, 1.0, &[all]), None);
        assert_eq!(wider(0, widths, 14.0, 1.0, &[]), None);
        // Room for two lines at most.
        let under = Rect::new(0.0, FIGHT.1 + 30.0, 640.0, 100.0);
        let over = Rect::new(0.0, 0.0, 640.0, FIGHT.0);
        assert_eq!(wider(last, widths, 14.0, 1.0, &[under, over]), Some(3));
    }

    #[test]
    fn the_strip_never_lies_over_the_fight() {
        let prompt = Rect::new(230.0, 298.0, 180.0, 20.0);
        let boss = Rect::new(165.0, 320.0, 310.0, 36.0);
        let me = Rect::new(306.0, 220.0, 28.0, 42.0);
        for scale in [1.0, 1.25, 1.5] {
            for lines in 1..=MAX_LINES {
                let size = V2::new(260.0, 14.0 * lines as f32) * scale;
                for taken in [vec![me], vec![me, prompt], vec![me, prompt, boss]] {
                    let at = place(size, &taken, None).expect("room");
                    let r = Rect::new(at.x, at.y, size.x, size.y);
                    assert!(at.y >= FIGHT.1 || at.y + size.y <= FIGHT.0, "{at:?}");
                    assert!(!taken.iter().any(|t| t.intersects(&r)));
                    // It stays put while it can, and goes when something comes.
                    assert_eq!(place(size, &taken, Some(at)), Some(at));
                    let mut more = taken.clone();
                    more.push(r);
                    assert_ne!(place(size, &more, Some(at)), Some(at));
                }
            }
        }
        // Free: under the fight, where subtitles are.
        let at = place(V2::new(260.0, 40.0), &[me], None).unwrap();
        assert_eq!((at.x, at.y), (190.0, FIGHT.1));
        // 150 % with a full feed and the quick bar: narrow, between them.
        let taken = [
            me,
            Rect::new(2.0, 220.0, 246.0, 136.0),
            Rect::new(448.0, 308.0, 190.0, 50.0),
            Rect::new(4.0, 2.0, 256.0, 196.0),
            Rect::new(496.0, 2.0, 140.0, 34.0),
            Rect::new(208.0, 74.0, 224.0, 36.0),
        ];
        assert!(place(V2::new(134.0, 26.0) * 1.5, &taken, None).is_some());
        // A full screen has no room; the caller shows fewer lines.
        let all = Rect::new(0.0, 0.0, 640.0, 360.0);
        assert_eq!(place(V2::new(260.0, 14.0), &[all], None), None);
    }
}
