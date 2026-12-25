//! Both clients played out, with whatever a network does to what they say: late, crossed, lost, cut
//! off after any message.

use std::collections::VecDeque;

use super::ask::{Asking, Came, No};
use super::watch::{Board, News};
use super::weights::Kind;
use super::*;
use crate::logic::loot::Rng;
use crate::logic::math::V2;
use crate::logic::stats::WeaponClass;
use coop_protocol::DuelMsg;

const DT: f32 = 1.0 / 60.0;
const A: PlayerId = PlayerId(3);
const B: PlayerId = PlayerId(8);
const RING: DuelRing = DuelRing {
    x0: 0.0,
    x1: 304.0,
    y: 80.0,
};
const IN: Ground = Ground {
    at_place: true,
    inside: true,
    far: false,
};

fn rules(hits: bool, best_of: u8) -> DuelRules {
    DuelRules {
        hits,
        best_of,
        even: true,
    }
}

/// One way of the connection: in order, each message `delay` late.
struct Way {
    wire: VecDeque<(f32, DuelMsg)>,
    delay: (f32, f32),
    /// Percent of the messages that never arrive.
    lost: u32,
    /// Nothing arrives after this many.
    cut_after: Option<u32>,
    sent: u32,
}

impl Way {
    fn send(&mut self, now: f32, m: DuelMsg, rng: &mut Rng) {
        self.sent += 1;
        if self.cut_after.is_some_and(|n| self.sent > n) || rng.chance(self.lost) {
            return;
        }
        let at = now + rng.range_f(self.delay.0, self.delay.1);
        let at = self.wire.back().map_or(at, |(t, _)| t.max(at));
        self.wire.push_back((at, m));
    }
}

struct Side {
    me: PlayerId,
    d: Duel,
    to: Way,
    /// Asleep until then.
    frozen: f32,
    ended: Option<(End, f32)>,
    rounds: Vec<Ordering>,
}

struct Game {
    t: f32,
    rng: Rng,
    s: [Side; 2],
    board: Board,
    news: Vec<News>,
}

impl Game {
    fn new(best_of: u8, seed: u32, delay: (f32, f32), lost: u32) -> Self {
        let side = |me, them| Side {
            me,
            d: Duel::new(77, them, rules(true, best_of), RING, 100),
            to: Way {
                wire: VecDeque::new(),
                delay,
                lost,
                cut_after: None,
                sent: 0,
            },
            frozen: 0.0,
            ended: None,
            rounds: Vec::new(),
        };
        Self {
            t: 0.0,
            rng: Rng::new(seed),
            s: [side(A, B), side(B, A)],
            board: Board::default(),
            news: Vec::new(),
        }
    }

    fn note(&mut self, i: usize, evs: Vec<Ev>) {
        for e in evs {
            match e {
                Ev::Round(o) => self.s[i].rounds.push(o),
                Ev::Ended(end) => {
                    assert!(self.s[i].ended.is_none(), "ended twice");
                    self.s[i].ended = Some((end, self.t));
                    if let End::Off(why) = end {
                        self.say(
                            i,
                            DuelMsg::Off {
                                id: 77,
                                why: why.num(),
                            },
                        );
                    }
                }
                _ => {}
            }
        }
    }

    fn say(&mut self, i: usize, m: DuelMsg) {
        let news = self.board.on_msg(self.s[i].me, &m);
        self.news.extend(news);
        self.s[i].to.send(self.t, m, &mut self.rng);
    }

    fn hurt(&mut self, i: usize, cost: u16) {
        let mut out = Vec::new();
        self.s[i].d.hurt(cost, &mut out);
        self.note(i, out);
    }

    fn step(&mut self, ground: [Ground; 2]) {
        self.t += DT;
        self.board.tick(DT);
        for (i, floor) in ground.into_iter().enumerate() {
            if self.s[i].frozen > self.t {
                continue;
            }
            let o = 1 - i;
            while let Some((_, m)) = self.s[o].to.wire.pop_front_if(|(t, _)| *t <= self.t) {
                let evs = match m {
                    DuelMsg::State(s) => self.s[i].d.on_snap(&s),
                    DuelMsg::Off { .. } if self.s[i].ended.is_none() => {
                        // (An answer to it would never end.)
                        let evs = self.s[i].d.off(Why::Gone);
                        self.s[i].ended = Some((End::Off(Why::Gone), self.t));
                        drop(evs);
                        Vec::new()
                    }
                    _ => Vec::new(),
                };
                self.note(i, evs);
            }
            let evs = self.s[i].d.tick(DT, floor);
            self.note(i, evs);
            if let Some(s) = self.s[i].d.take_say() {
                self.say(i, DuelMsg::State(s));
            }
        }
    }

    fn over(&self) -> bool {
        self.s.iter().all(|s| s.ended.is_some())
    }

    fn ends(&self) -> [End; 2] {
        self.s.each_ref().map(|s| s.ended.expect("no end").0)
    }

    /// Random blows until it is over; at most `secs`.
    fn play(&mut self, secs: f32, blows: u32) {
        let until = self.t + secs;
        while !self.over() && self.t < until {
            self.step([IN; 2]);
            for i in 0..2 {
                if self.rng.below(1000) < blows {
                    self.hurt(i, PER_HIT);
                }
            }
        }
    }
}

fn mirrored(e: [End; 2]) -> bool {
    matches!(
        e,
        [End::Won, End::Lost] | [End::Lost, End::Won] | [End::Drawn, End::Drawn]
    )
}

#[test]
fn both_come_to_the_same_end_however_late_the_words_are() {
    let mut seen = [0; 3];
    for seed in 1..400 {
        for best_of in [1, 3] {
            let mut g = Game::new(best_of, seed, (0.01, 0.45), 0);
            g.play(500.0, 25);
            let e = g.ends();
            assert!(mirrored(e), "seed {seed}: {e:?}");
            assert_eq!(
                g.s[0].rounds,
                g.s[1]
                    .rounds
                    .iter()
                    .map(|o| o.reverse())
                    .collect::<Vec<_>>()
            );
            let st = g.s[0].d.standing();
            seen[match e[0] {
                End::Won => 0,
                End::Lost => 1,
                _ => 2,
            }] += 1;
            // The watchers tell the same.
            let told = g
                .news
                .iter()
                .filter(|n| !matches!(n, News::Began(..)))
                .collect::<Vec<_>>();
            assert_eq!(told.len(), 1, "seed {seed}: {told:?}");
            match told[0] {
                News::Won { by, score, .. } => {
                    assert_eq!(*by == A, e[0] == End::Won);
                    let (x, y) = if *by == A {
                        (st.mine, st.theirs)
                    } else {
                        (st.theirs, st.mine)
                    };
                    assert_eq!(*score, (x, y));
                }
                n => assert_eq!((n, e[0]), (&News::Drawn(A, B), End::Drawn)),
            }
        }
    }
    assert!(seen[0] > 200 && seen[1] > 200, "{seen:?}");
}

/// The transport loses nothing while it holds; but even if it did, what is said every second mends it.
#[test]
fn lost_messages_are_made_up_for() {
    for seed in 1..200 {
        let mut g = Game::new(3, seed, (0.02, 0.2), 10);
        g.play(500.0, 25);
        let e = g.ends();
        assert!(mirrored(e), "seed {seed}: {e:?}");
    }
}

#[test]
fn a_connection_cut_after_any_message_ends_it_for_both_soon() {
    // (Both ways at once, one way only; the server says nothing about it here.)
    for way in 0..3 {
        for n in 0..90 {
            let mut g = Game::new(3, n + 1, (0.02, 0.1), 0);
            if way != 1 {
                g.s[0].to.cut_after = Some(n);
            }
            if way != 0 {
                g.s[1].to.cut_after = Some(n);
            }
            g.play(600.0, 25);
            let e = g.ends();
            assert_ne!(e, [End::Won, End::Won], "cut after {n}");
            assert_ne!(e, [End::Lost, End::Lost], "cut after {n}");
            // Nobody is left alone in the ring for long.
            let (a, b) = (g.s[0].ended.unwrap().1, g.s[1].ended.unwrap().1);
            assert!((a - b).abs() < SILENCE_SECS + 2.0, "{a} {b}");
        }
    }
}

#[test]
fn a_frozen_game_breaks_it_off() {
    let mut g = Game::new(1, 5, (0.05, 0.05), 0);
    while !g.s.iter().all(|s| s.d.fighting()) {
        g.step([IN; 2]);
    }
    let at = g.t;
    g.s[1].frozen = at + 20.0;
    while g.s[0].ended.is_none() {
        g.step([IN; 2]);
    }
    assert_eq!(g.s[0].ended.unwrap().0, End::Off(Why::Silent));
    assert!((g.t - at - SILENCE_SECS).abs() < 0.3, "{}", g.t - at);
    // It wakes, and hears so.
    g.play(30.0, 0);
    assert!(matches!(g.ends()[1], End::Off(_)));
}

#[test]
fn two_who_put_each_other_out_at_once_play_the_round_again_once() {
    let mut g = Game::new(1, 9, (0.1, 0.1), 0);
    for n in 0..2 {
        while !g.s.iter().all(|s| s.d.fighting()) {
            g.step([IN; 2]);
        }
        g.hurt(0, FULL);
        g.step([IN; 2]);
        g.hurt(1, FULL);
        for _ in 0..30 {
            g.step([IN; 2]);
        }
        assert_eq!(g.s[0].rounds.len(), n + 1);
        assert_eq!(g.s[0].rounds.last(), Some(&Ordering::Equal));
        assert_eq!(g.s[0].d.standing().again, n == 0);
    }
    assert_eq!(g.ends(), [End::Drawn, End::Drawn]);
}

#[test]
fn places_countdown_ring_and_time() {
    let mut g = Game::new(1, 2, (0.05, 0.05), 0);
    let away = Ground {
        at_place: false,
        inside: true,
        far: false,
    };
    // One dawdles: the countdown waits, but not for ever.
    for _ in 0..240 {
        g.step([IN, away]);
    }
    assert_eq!(g.s[0].d.phase, Phase::Places { ready: true });
    assert!(!g.s[1].d.fighting());
    // Nothing counts before the begin.
    g.hurt(0, 500);
    assert_eq!(g.s[0].d.light, FULL);
    let t = g.t;
    while !g.s.iter().all(|s| s.d.fighting()) {
        g.step([IN, away]);
        assert!(g.t < t + 12.0);
    }
    // Outside for three seconds in all, with a short look inside.
    let out = Ground {
        at_place: false,
        inside: false,
        far: false,
    };
    for i in 0..60 * 5 {
        g.step([if (60..80).contains(&i) { IN } else { out }, IN]);
        if i == 150 {
            assert!(g.s[0].ended.is_none());
        }
    }
    assert_eq!(g.ends(), [End::Lost, End::Won]);

    // Time up: more light wins.
    let mut g = Game::new(1, 3, (0.05, 0.05), 0);
    while !g.s.iter().all(|s| s.d.fighting()) {
        g.step([IN; 2]);
    }
    g.hurt(1, 1);
    for _ in 0..60 * 92 {
        g.step([IN; 2]);
    }
    assert_eq!(g.ends(), [End::Won, End::Lost]);
}

#[test]
fn whoever_gives_up_or_walks_out_loses_and_nobody_wins_twice() {
    for (seed, at) in (1..300).flat_map(|s| [(s, 0.5), (s, 4.0), (s, 9.0), (s, 14.0)]) {
        let mut g = Game::new(3, seed, (0.02, 0.4), 0);
        while g.t < at && !g.over() {
            g.play(DT * 1.5, 40);
        }
        let both = seed % 5 == 0;
        for i in 0..if both { 2 } else { 1 } {
            if g.s[i].ended.is_none() {
                let evs = g.s[i].d.give_up();
                g.note(i, evs);
            }
        }
        g.play(30.0, 40);
        let e = g.ends();
        assert_ne!(e, [End::Won, End::Won]);
        if e.iter().all(|e| matches!(e, End::Off(_))) {
            continue; // (Before it began.)
        }
        if !both {
            assert!(mirrored(e) || e == [End::Lost, End::Lost], "{e:?}");
        }
    }
    let mut d = Duel::new(1, B, rules(true, 1), RING, 1);
    // Whoever leaves before anything began has lost nothing, and nobody wins by it.
    assert_eq!(d.clone().they_left(), [Ev::Ended(End::Off(Why::Stale))]);
    assert_eq!(d.clone().give_up(), [Ev::Ended(End::Off(Why::Stale))]);
    let away = Ground { far: true, ..IN };
    assert_eq!(d.clone().tick(DT, away), [Ev::Ended(End::Off(Why::Stale))]);
    // (It began for them already, says their word.)
    let mut o = Duel::new(1, A, rules(true, 1), RING, 1);
    o.phase = Phase::Fight;
    d.on_snap(&o.snap());
    assert_eq!(d.clone().tick(DT, away), [Ev::Ended(End::Lost)], "far away");
    assert_eq!(d.they_left(), [Ev::Ended(End::Won)]);
    assert!(d.they_left().is_empty());
}

#[test]
fn rounds_add_up() {
    let st = |n, a: &[u16], b: &[u16]| {
        let s = standing(n, a, b);
        (s.mine, s.theirs, s.over)
    };
    use Ordering::*;
    assert_eq!(st(3, &[], &[]), (0, 0, None));
    assert_eq!(st(3, &[400], &[]), (0, 0, None), "one word is none");
    assert_eq!(st(1, &[400], &[0]), (1, 0, Some(Greater)));
    assert_eq!(st(3, &[400, 0], &[0, 10]), (1, 1, None));
    assert_eq!(st(3, &[400, 0, 0], &[0, 10, 20]), (1, 2, Some(Less)));
    assert_eq!(st(3, &[400, 200], &[0, 0]), (2, 0, Some(Greater)));
    // A drawn round is played again, the second one counts.
    assert_eq!(st(1, &[0], &[0]), (0, 0, None));
    assert_eq!(st(1, &[0, 0], &[0, 0]), (0, 0, Some(Equal)));
    assert_eq!(st(3, &[0, 9, 0, 5], &[0, 0, 0, 1]), (2, 0, Some(Greater)));
    assert_eq!(st(3, &[0, 9, 0, 0], &[0, 0, 0, 5]), (1, 1, Some(Equal)));
    // Never more rounds than a snapshot has room for.
    for a in 0..81u32 {
        let round = |i: u32| (a / 3u32.pow(i) % 3) as u16;
        let mine: Vec<u16> = (0..4).map(|i| u16::from(round(i) == 0)).collect();
        let theirs: Vec<u16> = (0..4).map(|i| u16::from(round(i) == 1)).collect();
        assert!(standing(3, &mine, &theirs).over.is_some());
    }
}

#[test]
fn the_victim_judges() {
    let still = Stance {
        since_dash: 9.0,
        since_hurt: 9.0,
        swing: None,
        facing: 1,
        x: 100.0,
    };
    let j = |s: Stance, k, from| judge(&s, k, from, 0.1, 0.5);
    assert_eq!(j(still, Kind::Swing, 120.0), How::Taken);
    let dashed = Stance {
        since_dash: 0.09,
        ..still
    };
    assert_eq!(j(dashed, Kind::Swing, 120.0), How::Dodged);
    assert_eq!(j(dashed, Kind::Ground, 100.0), How::Dodged);
    let shaken = Stance {
        since_hurt: 0.4,
        ..still
    };
    assert_eq!(j(shaken, Kind::Shot, 120.0), How::Nothing);
    assert_eq!(j(shaken, Kind::Ground, 120.0), How::Taken);
    let slash = Stance {
        swing: Some(0.15),
        ..still
    };
    assert_eq!(j(slash, Kind::Shot, 160.0), How::Deflected);
    assert_eq!(j(slash, Kind::Shot, 40.0), How::Taken, "from behind");
    assert_eq!(j(slash, Kind::Ground, 160.0), How::Taken);
    let late = Stance {
        swing: Some(0.21),
        ..still
    };
    assert_eq!(j(late, Kind::Swing, 120.0), How::Taken);

    let hits = rules(true, 1);
    let health = rules(false, 1);
    assert_eq!(cost(hits, Kind::Swing, 10, 1.7, false), PER_HIT);
    assert_eq!(cost(hits, Kind::Heavy, 999, 1.7, false), 2 * PER_HIT);
    assert_eq!(cost(hits, Kind::Swing, 64, 1.0, true), PER_HIT / 2);
    assert!(cost(hits, Kind::Ground, 10, 1.0, false) < PER_HIT / 2);
    assert_eq!(cost(health, Kind::Swing, 64, 1.0, false), 64);
    assert_eq!(cost(health, Kind::Swing, 100, 9.0, false), 170);
    assert_eq!(cost(health, Kind::Swing, u16::MAX, 1.0, false), 250);
    assert_eq!(
        (shown(1000), shown(1), shown(0), shown(995)),
        (100, 1, 0, 100)
    );
    assert_eq!((hits_left(1000), hits_left(1), hits_left(0)), (12, 1, 0));
    // Twelve light blows, eight middling ones or six hard ones put a light out.
    for (class, n) in [
        (WeaponClass::Spear, 12),
        (WeaponClass::Axe, 8),
        (WeaponClass::Hammer, 6),
    ] {
        let one = cost(
            hits,
            Kind::Swing,
            weights::hit(Some(class), Kind::Swing),
            1.0,
            false,
        );
        for i in 1..=n {
            let light = FULL.saturating_sub(one * i);
            assert_eq!(halves_left(light), 24 - 24 / n * i, "{class:?} {i}");
        }
        assert!(one * (n - 1) < FULL);
    }
}

#[test]
fn the_countdown_over_the_ring() {
    let at = |phase, left| sign(phase, left).map(|(f, _)| f);
    assert_eq!(at(COUNTING, 3.0), Some(0));
    assert_eq!(at(COUNTING, 2.01), Some(0));
    assert_eq!(at(COUNTING, 2.0), Some(1));
    assert_eq!(at(RESTING, 0.2), Some(2));
    assert_eq!(at(COUNTING, 0.0), None);
    assert_eq!(sign(FIGHTING, ROUND_SECS - 0.1), Some((3, 1.0)));
    assert!(sign(FIGHTING, ROUND_SECS - 0.8).unwrap().1 < 1.0);
    assert_eq!(at(FIGHTING, ROUND_SECS - 1.0), None);
    assert_eq!((at(AT_PLACE, 3.0), at(DONE, 0.0)), (None, None));
}

#[test]
fn asking() {
    let r = rules(false, 3);
    // A plain question.
    let mut b = Asking::default();
    assert_eq!(
        b.came(B, A, 1, r, true, false),
        Came::Show { withdraw: None }
    );
    assert_eq!(b.invited().unwrap().rules, r);
    assert_eq!(
        b.came(B, PlayerId(9), 2, r, true, false),
        Came::No(No::Busy)
    );
    // The same one again changes nothing, late or in a flood.
    for id in 1..50 {
        assert_eq!(b.came(B, A, id, r, true, false), Came::Nothing);
        b.tick(0.1, 1.0);
    }
    assert_eq!(b.invited().unwrap().id, 1);
    b.tick(1.5, 1.0);
    assert_eq!(b.came(B, A, 1, r, true, false), Came::Nothing);
    assert!(!b.withdrawn(A, 7));
    assert!(b.withdrawn(A, 1));
    b.tick(1.5, 1.0);
    assert_eq!(b.came(B, A, 3, r, false, false), Came::No(No::Off));
    b.tick(1.5, 1.0);
    assert_eq!(b.came(B, A, 3, r, true, true), Came::No(No::Busy));

    // After a no there is quiet for a minute, for them alone, and until we ask them ourselves.
    let mut b = Asking::default();
    b.refused(A);
    assert_eq!(b.came(B, A, 4, r, true, false), Came::No(No::Again));
    let mut c = b.clone();
    assert!(matches!(
        c.came(B, PlayerId(9), 5, r, true, false),
        Came::Show { .. }
    ));
    for _ in 0..60 {
        c = b.clone();
        b.tick(1.0, 1.0);
    }
    assert_eq!(c.came(B, A, 6, r, true, false), Came::No(No::Again));
    assert!(matches!(b.came(B, A, 6, r, true, false), Came::Show { .. }));
    let mut b = Asking::default();
    b.refused(A);
    b.ask(7, A, r);
    assert_eq!(b.came(B, A, 6, r, true, false), Came::Yes);

    // Both ask at once, whichever way round it is heard: the lower id's rules, one yes.
    let (mut a, mut b) = (Asking::default(), Asking::default());
    a.ask(10, B, r);
    b.ask(20, A, rules(true, 1));
    assert_eq!(a.came(A, B, 20, rules(true, 1), true, false), Came::Wait);
    assert_eq!(b.came(B, A, 10, r, true, false), Came::Yes);
    assert_eq!(b.now.unwrap().rules, r);
    assert_eq!(a.answered(B, 20), None);
    assert_eq!(a.answered(B, 10).unwrap().rules, r);
    assert_eq!(a.now, None);

    // Asking somebody else takes the first question back; an old one of ours gives way.
    let mut a = Asking::default();
    assert_eq!(a.ask(1, B, r), None);
    assert_eq!(a.ask(2, PlayerId(9), r), Some((B, 1)));
    assert_eq!(a.answered(B, 1), None, "too late");
    let mut early = a.clone();
    assert_eq!(early.came(A, B, 5, r, true, false), Came::No(No::Busy));
    a.tick(ask::ASK_SECS + 1.0, 1.0);
    assert_eq!(
        a.came(A, B, 5, r, true, false),
        Came::Show {
            withdraw: Some((PlayerId(9), 2))
        }
    );
    // Nobody answers.
    assert_eq!(a.tick(ask::ASK_SECS - 1.0, 1.0), None);
    assert_eq!(a.tick(2.0, 1.0).unwrap().id, 5);
    assert_eq!(a.now, None);
    a.ask(6, B, r);
    assert_eq!(a.left(A), None);
    assert_eq!(a.left(B).unwrap().id, 6);
}

#[test]
fn watchers_know_whoever_comes_late_too() {
    let snap = |foe, phase, ends: &[u16]| DuelSnap {
        id: 5,
        foe,
        rules: rules(true, 3),
        ring: RING,
        phase,
        left: 10.0,
        light: 600,
        ends: ends.to_vec(),
        gave_up: false,
        might: 1,
    };
    let say = |b: &mut Board, who, s| b.on_msg(who, &DuelMsg::State(s));
    let mut b = Board::default();
    assert_eq!(say(&mut b, A, snap(B, FIGHTING, &[0])), None);
    assert!(!b.duels(A) && !b.duels(B), "one alone can say anything");
    assert_eq!(b.all().count(), 0);
    assert_eq!(
        say(&mut b, B, snap(A, FIGHTING, &[300])),
        Some(News::Began(A, B))
    );
    assert!(b.duels(A) && b.duels(B));
    // Foes leave them alone at the ring, not on a walk through the zone.
    assert!(b.spared(A, V2::new(RING.x0 + 30.0, RING.y)));
    assert!(b.spared(A, V2::new(RING.x1 + 30.0, RING.y)));
    assert!(!b.spared(A, V2::new(RING.x1 + 100.0, RING.y)));
    // A third one can neither join in nor break it off.
    let c = PlayerId(1);
    let mut hoax = b.clone();
    say(&mut hoax, c, snap(A, FIGHTING, &[]));
    assert!(!hoax.duels(c) && hoax.duels(A) && hoax.duels(B));
    assert_eq!(hoax.on_msg(c, &DuelMsg::Off { id: 5, why: 0 }), None);
    assert!(hoax.duels(A) && hoax.duels(B));
    let off = b.clone().on_msg(B, &DuelMsg::Off { id: 5, why: 2 });
    assert_eq!(off, Some(News::Off(A, B, Why::Harm)));
    assert_eq!(b.score_of(B), (1, 0));
    assert_eq!(b.score_of(A), (0, 1));
    assert_eq!(b.all().count(), 1);
    let met = DuelMsg::Met {
        id: 5,
        seq: 1,
        how: 0,
        cost: 200,
        light: 400,
    };
    b.on_msg(A, &met);
    assert_eq!(b.of(A).unwrap().light, 400);
    // The end is told once.
    assert_eq!(say(&mut b, A, snap(B, DONE, &[0, 0])), None);
    assert!(matches!(
        say(&mut b, B, snap(A, DONE, &[300, 100])),
        Some(News::Won {
            by: B,
            over: A,
            score: (2, 0),
            gave_up: false
        })
    ));
    assert!(!b.duels(A));
    assert_eq!(say(&mut b, B, snap(A, DONE, &[300, 100])), None);
    b.tick(9.0);
    assert!(!b.any());
    // Coming in after the end shows nothing.
    assert_eq!(say(&mut b, A, snap(B, DONE, &[0, 0])), None);
    assert!(!b.any());

    // Somebody drops out of the world.
    let mut b = Board::default();
    say(&mut b, A, snap(B, FIGHTING, &[]));
    say(&mut b, B, snap(A, FIGHTING, &[]));
    assert_eq!(b.left(B, true), Some(News::Off(A, B, Why::Gone)));
    assert!(!b.duels(A));
}
