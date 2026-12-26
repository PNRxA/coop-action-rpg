//! The whole fight, played out by a party that is made up: who strikes, who shoots, who turns and carries, how often
//! somebody falls. Not how well people dodge (that is the bots' and the players' business), but how long the fight takes and that it
//! always goes on.

use super::*;
use crate::content::Content;
use crate::giant::{ZONE, hold};

const DT: f32 = 1.0 / 60.0;

fn ground() -> Ground {
    Ground::of(&Content::built_in().zone(ZONE).unwrap()).unwrap()
}

/// One of the made-up party.
struct Player {
    one: One,
    shoots: bool,
    /// Damage a second while they strike, in healths of a usual knot for one player.
    power: f32,
    falls_in: f32,
    back_in: f32,
}

struct Party {
    f: Fight,
    players: Vec<Player>,
    /// What is left of each part, and what it has when whole (for one player, by its share).
    hp: [f32; 6],
    ravels: f32,
    did: Vec<Did>,
    log: Vec<String>,
    falls: u32,
    /// Seconds until somebody of `n` falls, on average.
    every: f32,
}

/// Health of the parts, in seconds of blows of a usual player who strikes all the time.
fn whole(p: Part) -> f32 {
    match p {
        Part::KnotLeft | Part::KnotRight => 34.0,
        Part::SnagLeft | Part::SnagRight => 22.0,
        Part::Keeping | Part::Line => 48.0,
    }
}

impl Party {
    fn new(n: u32, power: f32, every: f32) -> Self {
        let g = ground();
        let mut f = Fight::new(g, 7 + n);
        let mut did = Vec::new();
        assert!(f.call(1000, Some(PlayerId(1)), &mut did));
        f.hurry();
        let players = (0..n).map(|i| Player {
            one: One {
                id: PlayerId(i + 1),
                feet: V2::new(g.mid - 200.0 + (i * 53 % 400) as f32, g.floor),
                stands: true,
            },
            shoots: i % 3 == 1,
            power,
            falls_in: every * (0.4 + 0.3 * i as f32),
            back_in: 0.0,
        });
        Self {
            players: players.collect(),
            f,
            hp: [0.0; 6],
            ravels: 0.0,
            did,
            log: Vec::new(),
            falls: 0,
            every,
        }
    }

    fn act(&mut self, i: usize, act: Act, arg: u32) -> bool {
        let one = self.players[i].one;
        self.f.act(one, act, arg, &mut self.did)
    }

    fn step(&mut self) {
        let g = self.f.g;
        let alive = |hp: f32| hp > 0.0;
        // What everybody does.
        for i in 0..self.players.len() {
            let p = &mut self.players[i];
            if !p.one.stands {
                p.back_in -= DT;
                if p.back_in <= 0.0 {
                    p.one.stands = true;
                    p.one.feet = V2::new(g.left + 40.0, g.floor);
                }
                continue;
            }
            if self.f.stage().fights() {
                p.falls_in -= DT;
                if p.falls_in <= 0.0 {
                    p.one.stands = false;
                    p.falls_in = self.every;
                    p.back_in = 8.0;
                    self.falls += 1;
                    let (id, feet) = (p.one.id, p.one.feet);
                    self.f.fell(id, feet, &mut self.did);
                    continue;
                }
            }
            let (shoots, power, id) = (p.shoots, p.power, p.one.id);
            let walk = |p: &mut Player, to: f32| {
                let dx = to - p.one.feet.x;
                p.one.feet.x += between(dx, -130.0 * DT, 130.0 * DT);
                p.one.feet.y = g.floor;
                dx.abs() < 26.0
            };
            // Somebody with a lantern brings it; every fourth fetches one that lies about; two turn each winch.
            if self.f.carries(id).is_some() {
                if walk(p, g.mid) {
                    self.act(i, Act::Bring, 0);
                }
                continue;
            }
            let lies: Vec<(u8, f32)> = (self.f.s.lanterns.iter())
                .filter(|l| l.by.is_none())
                .map(|l| (l.id, l.at[0]))
                .collect();
            let carrier = i % 4 == 0;
            if carrier && let Some((l, x)) = lies.first().copied() {
                if walk(p, x) {
                    self.act(i, Act::Take, l.into());
                }
                continue;
            }
            if self.f.stage() == Stage::Haul && (i % 4 <= 1 || self.players.len() < 4) {
                let side =
                    usize::from(self.f.s.winch[0] >= 100 || i % 2 == 1 && self.f.s.winch[1] < 100);
                if self.f.s.winch[side] < 100 {
                    let p = &mut self.players[i];
                    if walk(p, g.winches[side].x) {
                        self.act(i, Act::Turn, side as u32);
                    }
                    continue;
                }
            }
            // The others strike what there is.
            let p = &mut self.players[i];
            let parts = Part::ALL.map(|part| pose::part(&self.f.s, &g, part));
            let can = (0..6)
                .filter(|n| alive(self.hp[*n]))
                .filter_map(|n| parts[n].map(|r| (n, r)))
                .min_by_key(|(n, r)| {
                    let high = g.floor - r.pos.y > 110.0;
                    let far = (r.center().x - p.one.feet.x).abs() as i32;
                    far + if high && !shoots { 200 } else { 0 } + (*n as i32 + i as i32) % 2 * 90
                });
            if let Some((n, r)) = can {
                let there =
                    shoots && (r.center().x - p.one.feet.x).abs() < 220.0 || walk(p, r.center().x);
                if there {
                    // (Dodging, turning round: half of the time.)
                    let part = Part::ALL[n];
                    let share = crew::share(part, self.f.stage() == Stage::Over);
                    self.hp[n] -= power * 0.5 * DT * self.f.gives[n].min(255.0)
                        / 100.0
                        / (whole(part) * share * crew::health(self.f.crew()));
                }
            }
        }
        self.ravels = (self.ravels - DT * 0.25 * self.players.len() as f32).max(0.0);
        let people: Vec<One> = self.players.iter().map(|p| p.one).collect();
        let now = Now {
            people: &people,
            left: self.hp.map(|h| h.max(0.0)),
            ravels: self.ravels.ceil() as usize,
        };
        self.f.tick(DT, &now, &mut self.did);
        for d in std::mem::take(&mut self.did) {
            match d {
                Did::Up(p) => self.hp[p as usize] = 1.0,
                Did::Gone(p) => self.hp[p as usize] = 0.0,
                Did::Ravels(at) => self.ravels += at.len() as f32,
                Did::Log(l) => self.log.push(l),
                _ => {}
            }
        }
    }

    /// Until it is gone. How long the fight took, and whether it let go.
    fn plays(&mut self) -> (f32, bool) {
        let mut secs = 0.0;
        let mut won = false;
        let mut last = 1.0f32;
        for _ in 0..(60.0 * 60.0 * 25.0) as u32 {
            self.step();
            let s = &self.f.s;
            if self.f.stage() == Stage::Calm {
                return (secs, won);
            }
            secs = s.secs.max(secs);
            won |= self.f.stage() == Stage::LetsGo;
            if self.f.stage() != Stage::Goes {
                let hp = self.hp;
                let h = hold(s, |p| hp[p as usize]);
                // (Whoever comes and goes doesn't move the bar, nor does a new part of the fight. A winch runs back
                // a little.)
                assert!(h <= last + 0.045, "{h} after {last}: {:?}", self.log.last());
                last = h.min(last);
            }
            for side in 0..2 {
                let x = self.f.hand(side).x;
                let ok = x > self.f.g.left - 40.0 && x < self.f.g.right + 40.0;
                assert!(ok || s.stage < 2, "{x}: {:?} {:?}", s.hands, self.log);
            }
            assert!(s.lanterns.len() <= 16);
        }
        panic!("it never ends: {:#?}", self.log);
    }
}

/// A usual party needs about seven to ten minutes, one in the best gear there is about six, whatever its size.
#[test]
fn it_takes_as_long_for_one_as_for_thirty() {
    let mut table = String::new();
    let mut bad = Vec::new();
    for (what, power, lo, hi) in [("usual", 1.0, 6.0, 11.5), ("best", 3.0, 3.8, 8.5)] {
        for n in [1, 2, 4, 8, 16, 30] {
            let mut p = Party::new(n, power, 1e9);
            let (secs, won) = p.plays();
            let m = secs / 60.0;
            table += &format!("{what} {n}: {m:.1} min, won {won}\n");
            if !won || !(lo..hi).contains(&m) {
                bad.push(format!("{what} {n}: {m:.1}\n{:#?}", p.log));
            }
        }
    }
    println!("{table}");
    assert!(bad.is_empty(), "{table}\n{}", bad.join("\n"));
}

/// Weak ones win too, later: it gets tired. Falling all the time puts the lamp out.
#[test]
fn a_weak_party_wins_and_a_falling_one_does_not() {
    for n in [1, 4, 12] {
        let (secs, won) = Party::new(n, 0.45, 1e9).plays();
        assert!(won && secs < LONGEST, "{n}: {:.1} min", secs / 60.0);
        let mut p = Party::new(n, 1.0, 14.0);
        let (secs, won) = p.plays();
        assert!(!won, "{n} won, with {} falls in {secs:.0} s", p.falls);
        assert!(p.log.iter().any(|l| l.contains("it goes: ")));
    }
    // A few falls are nothing, alone as well.
    for (n, every) in [(1, 170.0), (4, 150.0), (16, 90.0)] {
        let mut p = Party::new(n, 1.0, every);
        let (_, won) = p.plays();
        assert!(won && p.falls > 1, "{n}: {} falls\n{:#?}", p.falls, p.log);
    }
}

/// People come and go in the middle.
#[test]
fn it_goes_on_whoever_comes_and_goes() {
    let mut p = Party::new(6, 1.0, 1e9);
    for _ in 0..60 * 100 {
        p.step();
    }
    let crew = p.f.crew();
    assert_eq!(crew, 6.0);
    let more = Party::new(12, 1.0, 1e9).players;
    p.players.extend(more.into_iter().skip(6));
    p.step();
    assert!(p.f.crew() - crew < 0.05, "it glides");
    for _ in 0..60 * 30 {
        p.step();
    }
    assert_eq!(p.f.crew(), 12.0);
    for gone in p.players.split_off(1) {
        p.f.left(gone.one.id, gone.one.feet, &mut p.did);
    }
    let (_, won) = p.plays();
    assert!(won);
    assert_eq!(p.f.crew(), 1.0);
}

/// Everybody has gone up again, or lies there.
#[test]
fn it_goes_when_nobody_is_left() {
    let after = |f: &dyn Fn(&mut Party)| {
        let mut p = Party::new(3, 1.0, 1e9);
        for _ in 0..60 * 60 {
            p.step();
        }
        assert!(p.f.stage().fights());
        f(&mut p);
        let mut secs = 0.0;
        while p.f.stage().fights() {
            let people: Vec<One> = p.players.iter().map(|p| p.one).collect();
            let now = Now {
                people: &people,
                left: p.hp,
                ravels: 0,
            };
            p.f.tick(DT, &now, &mut p.did);
            secs += DT;
            assert!(secs < 120.0);
        }
        assert_eq!(p.f.stage(), Stage::Goes);
        secs
    };
    let down = after(&|p| p.players.iter_mut().for_each(|p| p.one.stands = false));
    assert!((down - ALL_DOWN).abs() < 0.1);
    let roof = after(&|p| {
        let at = p.f.g.bell;
        p.players.iter_mut().for_each(|p| p.one.feet = at);
    });
    assert!((roof - NOBODY_OUT).abs() < 0.1);
}

/// A zone made again goes on where it was; nonsense makes nothing stumble.
#[test]
fn it_goes_on_from_what_the_wire_says() {
    let mut p = Party::new(4, 1.0, 1e9);
    for secs in [5, 60, 100, 60, 60, 60, 120] {
        for _ in 0..60 * secs {
            p.step();
        }
        let s = p.f.s.clone();
        p.f = Fight::from(s.clone(), p.f.g, 3);
        assert_eq!(p.f.s, s);
    }
    let (_, won) = p.plays();
    assert!(won);

    let bad = GiantHand {
        does: 99,
        no: 9,
        t: f32::NAN,
        len: f32::INFINITY,
        from: f32::NAN,
        to: 1e30,
    };
    for stage in 0..=9 {
        let s = GiantSnap {
            stage,
            t: f32::NEG_INFINITY,
            secs: f32::NAN,
            crew: u16::MAX,
            flame: 255,
            fed: 255,
            need: 0,
            flare: 255,
            hands: [bad; 2],
            head: bad,
            winch: [255; 2],
            turning: [255; 2],
            shut: 255,
            lanterns: vec![
                GiantLantern {
                    id: 1,
                    at: [f32::NAN, 0.0],
                    by: Some(PlayerId(9)),
                };
                300
            ],
            ..Default::default()
        };
        let mut f = Fight::from(s, ground(), 1);
        let one = One {
            id: PlayerId(1),
            feet: V2::new(f32::MAX, f32::MIN),
            stands: true,
        };
        let mut did = Vec::new();
        for i in 0..60 * 40 {
            for act in 0..9 {
                if let Some(a) = Act::from_num(act) {
                    f.act(one, a, i, &mut did);
                }
            }
            let now = Now {
                people: &[one],
                left: [0.5; 6],
                ravels: 3,
            };
            f.tick(DT, &now, &mut did);
            did.clear();
        }
        let all = [f.s.t, f.s.hands[0].from, f.s.hands[1].to];
        assert!(all.iter().all(|v| v.is_finite()));
    }
}

/// Between two warnings there is always a moment, and every blow has one that is long enough.
#[test]
fn warnings_come_one_after_another() {
    for n in [1, 8, 30] {
        let mut p = Party::new(n, 0.6, 1e9);
        let mut last = [0u16; 3];
        let mut since = 9.0f32;
        let mut seen = std::collections::BTreeSet::new();
        while p.f.stage() != Stage::LetsGo {
            p.step();
            since += DT;
            if !p.f.stage().fights() {
                continue;
            }
            let s = &p.f.s;
            let now = [s.hands[0].no, s.hands[1].no, s.head.no];
            for i in 0..3 {
                let h = if i < 2 { s.hands[i] } else { s.head };
                let warns = if i < 2 {
                    Does::from_num(h.does).warns()
                } else {
                    Looks::from_num(h.does).warns()
                };
                if now[i] != last[i] && warns {
                    // (Its second slap comes right after the first.)
                    let second = i < 2 && h.len < 1.0 && Does::from_num(h.does) == Does::Lift;
                    assert!(since >= APART - 0.02 || second, "{n}: {since:.2} s apart");
                    assert!(h.len >= 0.84, "{:?} {:.2}", h.does, h.len);
                    since = 0.0;
                    seen.insert((i.min(1) == 1 && i == 2, h.does));
                }
            }
            last = now;
        }
        // All of its moves come up in one fight.
        assert!(seen.len() >= 8, "{n}: {seen:?}");
    }
}

/// Whoever isn't there, or lies there, is far off, or carries something already.
#[test]
fn asked_for_what_can_not_be() {
    let mut p = Party::new(2, 1.0, 1e9);
    while p.f.s.lanterns.is_empty() {
        p.step();
        if p.f.s.secs > 60.0 {
            panic!("no lantern in a minute");
        }
    }
    let l = p.f.s.lanterns[0];
    let id: u32 = l.id.into();
    let at = |feet: V2, stands: bool| One {
        id: PlayerId(7),
        feet,
        stands,
    };
    let there = V2::from_arr(l.at);
    let mut did = Vec::new();
    let f = &mut p.f;
    assert!(!f.act(
        at(there + V2::new(200.0, 0.0), true),
        Act::Take,
        id,
        &mut did
    ));
    assert!(!f.act(at(there, false), Act::Take, id, &mut did));
    assert!(!f.act(at(there, true), Act::Take, id + 1, &mut did));
    assert!(!f.act(at(there, true), Act::Bring, 0, &mut did));
    assert!(f.act(at(there, true), Act::Take, id, &mut did));
    assert!(!f.act(at(there, true), Act::Take, id, &mut did));
    assert!(
        !f.act(at(there, true), Act::Turn, 0, &mut did),
        "not in this part"
    );
    assert!(f.busy(PlayerId(7)));
    let lamp = f.g.lamp();
    let before = f.s.fed;
    assert!(f.act(at(lamp, true), Act::Bring, 0, &mut did));
    assert_eq!((f.s.fed, f.busy(PlayerId(7))), (before + 1, false));
    // Nobody calls it twice, and the bell is for before.
    assert!(!f.call(5, None, &mut did) && !f.act(at(lamp, true), Act::Ring, 0, &mut did));
}

/// A usual player alone, and a few, strike a hand away before it lies over the lamp: that is what the fight says to do.
#[test]
fn a_hand_that_is_after_the_lamp_can_be_struck_away() {
    let part = Part::KnotRight;
    for (players, dps) in [(1.0f32, 0.5f32), (4.0, 0.5)] {
        // (So many of them strike it, for so much of the time.)
        let whole = whole(part) * crew::share(part, true) * crew::health(players);
        let (mut left, mut rate, mut t) = (1.0f32, 0.0f32, 0.0f32);
        while left > 0.0 && t < 60.0 {
            let give = crew::giving(crew::least_secs(part, true), rate, false) / 100.0;
            let took = players * dps / whole * DT * give;
            left -= took;
            rate += (took / DT - rate) * (DT / super::RATE_WINDOW);
            t += DT;
        }
        assert!((1.0..8.0).contains(&t), "{players}: {t:.1} s");
    }
}
