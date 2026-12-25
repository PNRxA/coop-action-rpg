//! The own things of the Cinderworks' and the Galewell's mini-bosses do what docs/MINIBOSSES.md says.

use super::super::*;
use super::own_middle::*;
use super::*;

const DT: f32 = 1.0 / 60.0;
const RIGHTWARDS: V2 = V2 { x: 40.0, y: 0.0 };
const LEFTWARDS: V2 = V2 { x: -40.0, y: 0.0 };

/// One of them on a flat endless floor at y 0, and its opponent.
struct Ring {
    b: EnemyBrain,
    pos: V2,
    vel: V2,
    foe: V2,
}

impl Ring {
    /// Asleep at `home`, its opponent at `foe`; struck once, and risen.
    fn new(key: &str, home: V2, foe: f32) -> Self {
        let def = catalog().kinds.iter().find(|k| k.key == key).unwrap();
        let mut r = Self {
            b: EnemyBrain::new(def, home, 10),
            pos: home,
            vel: V2::ZERO,
            foe: V2::new(foe, 0.0),
        };
        r.b.take_hit_from(1, RIGHTWARDS);
        while r.b.mode == Mode::Intro {
            r.step();
        }
        r
    }

    fn step(&mut self) -> Vec<BrainEvent> {
        let targets = [self.foe];
        let mut s = Sense::new(DT, self.pos, &targets);
        s.vel = self.vel;
        s.on_floor = self.pos.y >= 0.0;
        let d = self.b.tick(&s);
        self.vel = V2::new(d.vx, d.vy.unwrap_or(self.vel.y));
        if d.gravity {
            self.vel.y = (self.vel.y + 900.0 * DT).min(400.0);
        }
        self.pos += self.vel * DT;
        if self.pos.y >= 0.0 {
            self.pos.y = 0.0;
            self.vel.y = self.vel.y.min(0.0);
        }
        std::mem::take(&mut self.b.events)
    }

    /// Goes on until `done` (20 s at most). Every event with when it came.
    #[track_caller]
    fn until(&mut self, done: impl Fn(&Self) -> bool) -> Vec<(f32, BrainEvent)> {
        let mut out = Vec::new();
        for i in 0..1200 {
            if done(self) {
                return out;
            }
            out.extend(self.step().into_iter().map(|e| (i as f32 * DT, e)));
        }
        panic!(
            "{}: stuck in {:?} {:?} at {:?}, its opponent at {:?}: {:?}",
            self.b.def.key,
            self.b.mode,
            self.b.n,
            self.pos,
            self.foe,
            self.b.wire()
        );
    }

    fn run(&mut self, secs: f32) -> Vec<(f32, BrainEvent)> {
        let n = (secs / DT) as usize;
        (0..n)
            .flat_map(|i| {
                let ev = self.step();
                ev.into_iter().map(move |e| (i as f32 * DT, e))
            })
            .collect()
    }

    /// Until its move `k` is in `mode`, its opponent standing where that move reaches.
    #[track_caller]
    fn to(&mut self, k: u8, mode: Mode) {
        self.until(|r| r.b.k == k && r.b.mode == mode);
    }

    /// Makes `k` its next move.
    #[track_caller]
    fn next(&mut self, k: u8) {
        self.until(|r| r.b.mode == Mode::Chase);
        self.b.w = k;
    }

    /// The HP a blow takes that would take 100.
    fn blow(&mut self, knock: V2) -> i32 {
        self.b.hp = self.b.max_hp;
        self.b.take_hit_from(100, knock);
        self.b.max_hp - self.b.hp
    }

    /// Another client's picture of it, from the wire.
    fn puppet(&self) -> EnemyBrain {
        let mut c = EnemyBrain::new(self.b.def, self.b.home, 10);
        c.restore(&self.b.wire());
        c.hp = self.b.hp;
        c.facing = self.b.facing;
        c
    }

    /// Everything every client works out for itself is the same on another one.
    fn same_on_the_wire(&self) {
        let (a, b, p) = (&self.b, &self.puppet(), self.pos);
        assert_eq!(danger(a, p), danger(b, p));
        assert_eq!(burst(a, p), burst(b, p));
        assert_eq!(a.strike(p), b.strike(p));
        assert_eq!(a.hurt_rect(p), b.hurt_rect(p));
        assert_eq!(a.contact_damage(), b.contact_damage());
        assert_eq!(a.vulnerable(), b.vulnerable());
        assert_eq!(a.sprite_anim(self.vel), b.sprite_anim(self.vel));
        assert_eq!(pose::clip(a), pose::clip(b));
        for k in [RIGHTWARDS, LEFTWARDS] {
            assert_eq!(damage_pct(a, k), damage_pct(b, k));
        }
        assert_eq!((pressure(a), door_open(a)), (pressure(b), door_open(b)));
        assert_eq!((planted(a), by_banner(a)), (planted(b), by_banner(b)));
        assert_eq!((wind(a), hands_shown(a)), (wind(b), hands_shown(b)));
        for x in [-100.0, 100.0] {
            let q = p + V2::new(x, 0.0);
            assert_eq!(blow(a, p, q), blow(b, p, q));
        }
    }
}

const FLOOR: V2 = V2::ZERO;
const HUNG: V2 = V2 { x: 0.0, y: -90.0 };

fn shots(ev: &[(f32, BrainEvent)], key: &str) -> Vec<(f32, V2, V2, f32)> {
    ev.iter()
        .filter_map(|(t, e)| match e {
            BrainEvent::Fire {
                kind,
                pos,
                vel,
                delay,
            } if *kind == projectile_id(key) => Some((*t, *pos, *vel, *delay)),
            _ => None,
        })
        .collect()
}

#[test]
fn puppets_see_what_the_authority_does() {
    for (key, home) in [
        ("grist", FLOOR),
        ("slagwife", FLOOR),
        ("wheeze", FLOOR),
        ("strongbox", FLOOR),
        ("gantry", HUNG),
        ("kiteabbot", HUNG),
        ("weathercock", FLOOR),
        ("cantor", FLOOR),
        ("standard", FLOOR),
        ("heldbreath", FLOOR),
        ("saintnobody", FLOOR),
    ] {
        let mut r = Ring::new(key, home, 60.0);
        for i in 0..240 {
            r.foe.x = [60.0, 40.0, 110.0, -70.0][i / 20 % 4];
            r.run(0.13);
            if i % 6 == 0 {
                r.b.take_hit_from(1, RIGHTWARDS);
            }
            r.same_on_the_wire();
        }
    }
}

#[test]
fn grist_gets_faster_until_he_must_let_off_steam() {
    let mut r = Ring::new("grist", FLOOR, 60.0);
    let ev = r.run(30.0);
    let winds: Vec<(AttackId, f32)> = ev
        .iter()
        .filter_map(|(_, e)| match e {
            BrainEvent::Telegraph { attack, secs, .. } => Some((*attack, *secs)),
            _ => None,
        })
        .take(8)
        .collect();
    for lap in winds.chunks(4) {
        let secs: Vec<f32> = lap.iter().map(|w| w.1).collect();
        for (a, want) in secs.iter().zip([0.7, 0.7 * 0.85, 0.7 * 0.7, 1.0]) {
            assert!((a - want).abs() < 1e-3, "{winds:?}");
        }
        assert!(lap[..3].iter().all(|w| w.0 != AttackId::Own));
        assert_eq!(lap[3].0, AttackId::Own, "{winds:?}");
    }
    // The burst is where the ring was drawn, and he is cold and open after it.
    r.to(2, Mode::Windup);
    let ring = danger(&r.b, r.pos);
    r.to(2, Mode::Attack);
    let (c, rad) = burst(&r.b, r.pos).unwrap();
    assert_eq!(ring, vec![Danger::Circle(c, rad)]);
    r.to(2, Mode::Recover);
    assert!(r.b.vulnerable() && r.b.t > 2.5 && pressure(&r.b) == 0.0);
}

#[test]
fn the_slagwife_pours_where_it_was_marked_and_never_too_much() {
    let mut r = Ring::new("slagwife", FLOOR, 70.0);
    r.to(2, Mode::Windup);
    let marks = danger(&r.b, r.pos);
    assert_eq!(marks.len(), 3);
    let ev = r.until(|r| r.b.mode == Mode::Recover);
    let pools = shots(&ev, "slagwife_pool");
    assert_eq!(pools.len(), 3);
    for (_, p, _, _) in &pools {
        let there = |d: &Danger| matches!(d, Danger::Box(b) if (b.center().x - p.x).abs() < 1.0);
        assert!(marks.iter().any(there), "{p:?} {marks:?}");
        assert_eq!(p.y, 0.0);
    }
    // Over a long fight there are never more than four.
    let ev = r.run(90.0);
    let all: Vec<f32> = shots(&ev, "slagwife_pool").iter().map(|p| p.0).collect();
    assert!(all.len() >= 12);
    for t in &all {
        let lying = all
            .iter()
            .filter(|u| (0.0..7.0).contains(&(t - *u)))
            .count();
        assert!(lying <= 4, "{lying} pools at {t}");
    }
}

#[test]
fn a_pool_cools_from_the_edges_in() {
    let full = 42.0;
    assert_eq!(pool_width(full, 0.0), full);
    assert_eq!(pool_width(full, 2.0), full);
    let mut was = full;
    for i in 0..=70 {
        let w = pool_width(full, i as f32 / 10.0);
        assert!(w <= was);
        was = w;
    }
    assert!(was < 8.0);
}

#[test]
fn wheeze_blows_away_who_stands_in_front_of_it() {
    let mut r = Ring::new("wheeze", FLOOR, 80.0);
    r.to(2, Mode::Windup);
    let at = |x: f32| r.pos + V2::new(x, 0.0);
    assert_eq!(blow(&r.b, r.pos, at(80.0)), 0.0, "not before it blows");
    r.to(2, Mode::Attack);
    let p = r.pos;
    let at = |x: f32, y: f32| p + V2::new(x, y);
    let push = blow(&r.b, p, at(80.0, 0.0));
    assert!(push > 0.0);
    // On the floor one walks against it (120 px/s, 60 % of the wind).
    assert!(push * 0.6 < 110.0 && push > 120.0);
    assert_eq!(blow(&r.b, p, at(-30.0, 0.0)), 0.0, "behind it");
    assert_eq!(blow(&r.b, p, at(300.0, 0.0)), 0.0, "far off");
    assert_eq!(blow(&r.b, p, at(80.0, -80.0)), 0.0, "above it");
    let ev = r.until(|r| r.b.mode == Mode::Recover);
    let last = ev.last().unwrap().0;
    assert_eq!(shots(&ev, "wheeze_spark").len(), 4);
    assert!(last < 1.7);
    assert!(r.b.vulnerable() && r.b.t > 1.6, "empty");
}

#[test]
fn the_strongbox_is_hurt_only_with_its_door_open() {
    let mut r = Ring::new("strongbox", FLOOR, 45.0);
    let (mut shut, mut open) = (0, 0);
    for _ in 0..1500 {
        r.step();
        let k = usize::from(r.b.k);
        let snaps_or_spits = matches!(r.b.mode, Mode::Attack | Mode::Recover) && k != 1;
        assert_eq!(door_open(&r.b), snaps_or_spits, "{:?} {k}", r.b.mode);
        assert_eq!(r.b.vulnerable(), snaps_or_spits, "gold only when open");
        let took = r.blow(RIGHTWARDS);
        if snaps_or_spits {
            assert_eq!(took, 130);
            open += 1;
        } else {
            assert_eq!(took, 10);
            shut += 1;
        }
    }
    assert!(open > 300 && shut > 300);
    r.foe.x = r.pos.x + 80.0;
    r.next(2);
    r.to(2, Mode::Attack);
    let ev = r.until(|r| r.b.mode == Mode::Recover);
    assert_eq!(shots(&ev, "strongbox_ember").len(), 4);
}

#[test]
fn gantry_keeps_to_its_rail_and_its_claw_sticks_in_the_floor() {
    let mut r = Ring::new("gantry", HUNG, 60.0);
    r.to(0, Mode::Attack);
    let mark = danger(&r.b, r.pos);
    assert_eq!(mark, vec![Danger::Spot(V2::new(60.0, 0.0))]);
    assert!((r.pos.x - 60.0).abs() < 4.0, "over its mark: {:?}", r.pos);
    r.to(0, Mode::Recover);
    assert!(r.pos.y > -14.0 && r.b.vulnerable(), "{:?}", r.pos);
    let mut up = 0;
    for _ in 0..1800 {
        r.step();
        if r.b.mode == Mode::Windup {
            assert!((r.pos.y - HUNG.y).abs() < 14.0, "{:?}", r.pos);
            up += 1;
        }
    }
    assert!(up > 100);
}

#[test]
fn gantrys_ingots_are_marked_ahead_of_it() {
    let mut r = Ring::new("gantry", HUNG, 100.0);
    r.next(2);
    r.to(2, Mode::Attack);
    let (x0, dir) = (r.pos.x, f32::from(r.b.facing));
    let ev = r.until(|r| r.b.mode == Mode::Recover);
    let ingots = shots(&ev, "gantry_ingot");
    assert_eq!(ingots.len(), 4);
    for (i, (t, p, _, delay)) in ingots.iter().enumerate() {
        let me = x0 + dir * 190.0 * t;
        assert!((p.x - me) * dir > 100.0, "{i}: mark {} me {me}", p.x);
        assert!(*delay >= 0.7 && p.y == 0.0);
        // (It has gone past whoever it is after by the end.)
        assert!((p.x - 100.0).abs() < 130.0, "{i}: {p:?}");
        if i > 0 {
            let gap = (p.x - ingots[i - 1].1.x).abs();
            assert!(gap > 45.0, "room to stand between them: {gap}");
        }
    }
}

#[test]
fn the_kite_reaches_nobody_beyond_its_string_and_hangs_when_baited() {
    // Somebody close: it dives and sweeps without trouble.
    let mut r = Ring::new("kiteabbot", HUNG, 50.0);
    for _ in 0..1800 {
        r.step();
        assert_ne!(r.b.mode, Mode::Stunned);
        assert!((r.pos - peg(&r.b)).length() <= STRING + 6.0);
    }
    // Just out of reach: the string snaps taut.
    r.foe.x = 220.0;
    r.until(|r| r.b.mode == Mode::Stunned);
    assert!(r.b.t > 2.9 && r.b.vulnerable());
    let at = r.pos;
    r.run(0.2);
    assert!((r.pos - peg(&r.b)).length() < (at - peg(&r.b)).length() - 30.0);
    r.run(1.5);
    assert!(r.pos.y > -20.0, "in reach of a blade: {:?}", r.pos);
    for _ in 0..1800 {
        r.step();
        assert!((r.pos - peg(&r.b)).length() <= STRING + 8.0);
    }
}

#[test]
fn a_sweep_of_the_kite_comes_low_and_can_be_jumped() {
    let mut r = Ring::new("kiteabbot", HUNG, 30.0);
    r.next(2);
    r.to(2, Mode::Attack);
    assert!(r.b.contact_damage().is_some());
    let mut low = f32::MIN;
    while r.b.mode == Mode::Attack {
        r.step();
        low = low.max(r.pos.y);
    }
    // (Its body is 30 px high: a jump of 48 clears it.)
    assert!((-10.0..-2.0).contains(&low), "{low}");
}

#[test]
fn blows_from_windward_ring_off_the_weathercock() {
    let mut r = Ring::new("weathercock", FLOOR, 50.0);
    let mut turns = Vec::new();
    let mut was = wind(&r.b).unwrap().0;
    for i in 0..1500 {
        r.step();
        let (dir, left) = wind(&r.b).unwrap();
        assert!((0.0..=5.0).contains(&left));
        if dir != was {
            was = dir;
            turns.push(i as f32 * DT);
        }
        // Blown at from the left, a blow from the left (pushing right) rings off.
        assert_eq!(damage_pct(&r.b, V2::new(dir * 40.0, 0.0)), 15);
        assert_eq!(damage_pct(&r.b, V2::new(dir * -40.0, 0.0)), 100);
        assert_eq!(damage_pct(&r.b, V2::new(dir * 5.0, 40.0)), 100);
    }
    assert!(turns.len() >= 4, "{turns:?}");
    for w in turns.windows(2) {
        assert!((w[1] - w[0] - 5.0).abs() < 0.12, "{turns:?}");
    }
    // A zone made again keeps to the time.
    let left = wind(&r.b).unwrap().1;
    r.b = r.puppet();
    let was = wind(&r.b).unwrap().0;
    r.run(left - 0.2);
    assert_eq!(wind(&r.b).unwrap().0, was);
    r.run(0.4);
    assert_eq!(wind(&r.b).unwrap().0, -was);
}

#[test]
fn cantors_phrase_bursts_in_the_order_it_was_sung() {
    let mut orders = std::collections::BTreeSet::new();
    for x in 60..90 {
        let mut r = Ring::new("cantor", FLOOR, x as f32);
        r.next(2);
        r.to(2, Mode::Attack);
        let ev = r.until(|r| r.b.mode == Mode::Recover);
        let notes = shots(&ev, "cantor_chime");
        assert_eq!(notes.len(), 3);
        let bursts: Vec<f32> = notes.iter().map(|n| n.0 + n.3).collect();
        for i in 1..3 {
            assert!((bursts[i] - bursts[i - 1] - 0.5).abs() < 0.05, "{bursts:?}");
            // Room between: the spots don't lie on each other.
            assert!((notes[i].1 - notes[i - 1].1).length() > 44.0);
        }
        // All three have lit before the first goes.
        assert!(notes[2].0 + 0.3 < bursts[0]);
        orders.insert(notes.iter().map(|n| n.1.x as i32 - x).collect::<Vec<_>>());
    }
    assert!(orders.len() >= 3, "{orders:?}");
}

#[test]
fn the_standard_holds_by_its_banner_until_lured_or_worn_down() {
    let mut r = Ring::new("standard", FLOOR, 40.0);
    assert_eq!(r.blow(RIGHTWARDS), 100);
    r.next(2);
    r.to(2, Mode::Attack);
    assert!(planted(&r.b).is_none(), "still in its hands");
    r.to(2, Mode::Recover);
    let (foot, _) = planted(&r.b).unwrap();
    assert_eq!(r.blow(RIGHTWARDS), 30, "and it isn't open there");
    // It doesn't leave it by itself, nor plant a second.
    r.foe.x = foot.x + 100.0;
    for _ in 0..240 {
        r.step();
        if r.b.mode == Mode::Chase {
            assert!((r.pos.x - foot.x).abs() < WARD + 1.0);
        }
        if r.b.mode == Mode::Attack && r.b.k == 1 {
            break;
        }
    }
    // Its leap carries it off to whoever stands far enough away.
    r.foe.x = foot.x + 160.0;
    r.to(1, Mode::Recover);
    assert!(!by_banner(&r.b), "{:?} {foot:?}", r.pos);
    assert_eq!(r.blow(LEFTWARDS), 130);
    // Left alone it goes back to it.
    r.foe.x = foot.x + 150.0;
    r.b.mini.ready = [9.0; 3];
    r.until(|r| by_banner(&r.b));
    // (One blow by it has landed already, before it was lured off.)
    for i in 1..8 {
        assert!(planted(&r.b).is_some(), "{i}");
        r.blow(LEFTWARDS);
    }
    assert!(planted(&r.b).is_none(), "it took it up again");
    assert_eq!(damage_pct(&r.b, LEFTWARDS), 100);
}

#[test]
fn the_held_breath_bursts_as_wide_as_it_is_full() {
    let burst_after = |hits_a_second: f32| {
        let mut r = Ring::new("heldbreath", FLOOR, 60.0);
        r.b.mini.ready[2] = 10.0;
        let mut i = 0.0;
        while !(r.b.mode == Mode::Attack && r.b.k == 2) {
            r.step();
            i += hits_a_second * DT;
            if i >= 1.0 {
                i -= 1.0;
                r.blow(RIGHTWARDS);
            }
        }
        let ring = burst(&r.b, r.pos).unwrap().1;
        let big = r.b.size().x;
        r.to(2, Mode::Recover);
        assert!(r.b.vulnerable() && r.b.size().x <= big, "flat");
        assert!((r.b.size().x - 38.0 * 0.8).abs() < 0.1);
        (ring, big)
    };
    let (wide, big) = burst_after(0.0);
    let (small, slim) = burst_after(1.5);
    assert!((110.0..=120.0).contains(&wide), "{wide}");
    assert!((44.0..60.0).contains(&small), "{small}");
    assert!(big > 48.0 && slim < 36.0, "{big} {slim}");
}

#[test]
fn saint_nobodys_hands_take_its_blows_and_it_kneels_without() {
    let mut r = Ring::new("saintnobody", FLOOR, 30.0);
    for left in (0..HANDS).rev() {
        assert!(r.blow(RIGHTWARDS) <= 1);
        assert_eq!(hands_shown(&r.b), left);
    }
    assert_eq!(r.b.mode, Mode::Stunned);
    assert!(r.b.vulnerable() && r.b.t > 3.9);
    assert_eq!(r.blow(RIGHTWARDS), 130);
    r.until(|r| r.b.mode != Mode::Stunned);
    assert_eq!(hands_shown(&r.b), HANDS, "they come back");
    // Burning goes past the hands and takes none.
    assert_eq!(r.blow(V2::ZERO), 100);
    assert_eq!(hands_shown(&r.b), HANDS);
}

#[test]
fn a_thrown_hand_is_gone_and_a_struck_one_for_good() {
    let mut r = Ring::new("saintnobody", FLOOR, 120.0);
    r.next(1);
    r.to(1, Mode::Recover);
    assert_eq!(hands_shown(&r.b), 4);
    // The great throw takes all that are left; then it kneels.
    r.next(2);
    r.to(2, Mode::Attack);
    let ev = r.until(|r| r.b.mode == Mode::Stunned);
    assert_eq!(shots(&ev, "saintnobody_hand").len(), 4);
    assert_eq!(hands_shown(&r.b), 0);
    struck(&mut r.b, "saintnobody_hand");
    struck(&mut r.b, "saintnobody_hand");
    struck(&mut r.b, "wheeze_spark");
    r.until(|r| r.b.mode == Mode::Chase);
    assert_eq!((hands_there(&r.b), hands_shown(&r.b)), (4, 4));
    // Two always come back, however many are struck away.
    for _ in 0..9 {
        struck(&mut r.b, "saintnobody_hand");
    }
    assert_eq!((hands_there(&r.b), hands_shown(&r.b)), (2, 2));
    // Once they have taken their blows nothing keeps one off. (The last one goes when it has made a
    // move since it knelt.)
    r.until(|r| r.b.mode == Mode::Windup);
    r.next(0);
    r.foe.x = r.pos.x + 30.0;
    r.to(0, Mode::Attack);
    r.blow(RIGHTWARDS);
    r.blow(RIGHTWARDS);
    assert_eq!(hands_shown(&r.b), 0);
    assert!(r.blow(RIGHTWARDS) >= 100);
}

#[test]
fn saint_nobody_gets_a_move_in_between_two_kneels() {
    let mut r = Ring::new("saintnobody", FLOOR, 30.0);
    for _ in 0..4 {
        struck(&mut r.b, "saintnobody_hand");
    }
    let (mut kneels, mut moved) = (0, true);
    let mut was = r.b.mode;
    for i in 0..1800 {
        if i % 20 == 0 {
            r.blow(RIGHTWARDS);
        }
        r.step();
        if r.b.mode == Mode::Stunned && was != Mode::Stunned {
            assert!(moved, "knelt twice without a move");
            kneels += 1;
            moved = false;
        }
        moved |= r.b.mode == Mode::Attack;
        was = r.b.mode;
    }
    assert!(kneels >= 3, "{kneels}");
}
