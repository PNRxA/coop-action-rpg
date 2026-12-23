//! Foes at range: a shooter far away or on a ledge, for every kind and boss, and proof that
//! nothing changes up close.

use super::rouse::{COVER, FAR, LEAP, RANGED_LOOKS};
use super::*;
use crate::logic::projectile::{Projectile, Step};

const DT: f32 = 1.0 / 60.0;

fn brain(key: &str) -> EnemyBrain {
    EnemyBrain::new(catalog().by_name(key).unwrap(), V2::ZERO, 1)
}

/// Flat floor at y = 0 between two walls, one-way ledges over it and pits in it.
struct World {
    pos: V2,
    vel: V2,
    on_floor: bool,
    wall: i8,
    walls: (f32, f32),
    /// (left, right, height)
    ledges: Vec<(f32, f32, f32)>,
    pit: Option<(f32, f32)>,
    shots: Vec<Projectile>,
}

impl World {
    fn new() -> Self {
        Self {
            pos: V2::ZERO,
            vel: V2::ZERO,
            on_floor: true,
            wall: 0,
            walls: (-1000.0, 1000.0),
            ledges: Vec::new(),
            pit: None,
            shots: Vec::new(),
        }
    }

    /// Floor heights under `x`.
    fn floors(&self, x: f32) -> impl Iterator<Item = f32> + '_ {
        let hole = self.pit.is_some_and(|(a, b)| x > a && x < b);
        self.ledges
            .iter()
            .filter(move |(a, b, _)| x >= *a && x <= *b)
            .map(|l| -l.2)
            .chain((!hole).then_some(0.0))
    }

    fn step(&mut self, b: &mut EnemyBrain, targets: &[V2]) -> Vec<BrainEvent> {
        let ahead = self.pos.x + f32::from(b.facing) * (b.size().x / 2.0 + 3.0);
        // What the kinds that look around are told of it.
        let ground: Vec<Rect> = match self.pit {
            Some((a, b)) => vec![
                Rect::new(-2000.0, 0.0, 2000.0 + a, 64.0),
                Rect::new(b, 0.0, 2000.0 - b, 64.0),
            ],
            None => vec![Rect::new(-2000.0, 0.0, 4000.0, 64.0)],
        };
        let ledges: Vec<Rect> = self
            .ledges
            .iter()
            .map(|(a, b, h)| Rect::new(*a, -h, b - a, 16.0))
            .collect();
        let mut s = Sense::new(DT, self.pos, targets);
        s.footing = b.def.needs_footing().then_some(Footing {
            solids: &ground,
            platforms: &ledges,
            gates: &[],
            span: self.walls,
        });
        s.vel = self.vel;
        s.on_floor = self.on_floor;
        s.wall = self.wall;
        s.ledge = self.on_floor && !self.floors(ahead).any(|y| (y - self.pos.y).abs() < 4.0);
        let d = b.tick(&s);
        if let Some(p) = d.snap {
            self.pos = p;
        }
        self.vel.x = d.vx;
        if let Some(vy) = d.vy {
            self.vel.y = vy;
        }
        if d.gravity {
            self.vel.y = (self.vel.y + rouse::GRAVITY * DT).min(400.0);
        }
        let before = self.pos;
        self.pos += self.vel * DT;
        self.on_floor = false;
        let land = self
            .floors(self.pos.x)
            .filter(|y| before.y <= y + 0.01 && self.pos.y >= *y)
            .min_by(f32::total_cmp);
        if let Some(y) = land {
            self.pos.y = y;
            self.vel.y = 0.0;
            self.on_floor = true;
        }
        self.wall = 0;
        let half = b.size().x / 2.0;
        if self.pos.x - half <= self.walls.0 {
            self.pos.x = self.walls.0 + half;
            self.wall = -1;
        } else if self.pos.x + half >= self.walls.1 {
            self.pos.x = self.walls.1 - half;
            self.wall = 1;
        }
        let ev = std::mem::take(&mut b.events);
        for e in &ev {
            if let BrainEvent::Fire {
                kind,
                pos,
                vel,
                delay,
            } = e
            {
                let p = projectile_def(*kind).unwrap();
                self.shots.push(Projectile::new(p, *pos, *vel, *delay));
            }
        }
        // One-way ledges don't stop shots (`Level::solids`).
        let floor = [Rect::new(-2000.0, 0.0, 4000.0, 64.0)];
        self.shots
            .retain_mut(|p| p.step(DT, &floor) == Step::Flying);
        ev
    }

    /// Whether anything of the foe's touches a player who stands still at `feet`.
    fn hurts(&self, b: &EnemyBrain, feet: V2) -> bool {
        let me = Rect::from_feet(feet, 12.0, 26.0);
        self.shots
            .iter()
            .any(|p| p.live() && p.rect().intersects(&me))
            || (b.contact_damage().is_some() && b.contact_rect(self.pos).intersects(&me))
            || b.strike(self.pos).is_some_and(|s| s.0.intersects(&me))
            || beacon::beam(b, self.pos).is_some_and(|l| l.hits(&me))
    }
}

/// A shot by someone at `from`: it flies straight at the body.
fn shoot(b: &mut EnemyBrain, w: &World, from: V2, damage: i32) -> HitResult {
    let chest = from - V2::new(0.0, 12.0);
    let to = w.pos - V2::new(0.0, b.size().y / 2.0);
    b.take_shot(damage, (to - chest).normalized() * 140.0, w.pos, from)
}

/// What became of it in `secs` of a shot every 0.8 s from `from`.
#[derive(Debug, Default)]
struct Outcome {
    /// Seconds until it moved 30 px, took cover, or began an attack.
    acted: Option<f32>,
    /// Seconds until it was close, or something of it touched the shooter.
    reached: Option<f32>,
    attacks: u32,
    covered: bool,
    landed: u32,
    blocked: u32,
    /// Damage that got through, percent of what was shot.
    through: i32,
}

fn shoot_at(b: &mut EnemyBrain, w: &mut World, from: V2, secs: f32) -> Outcome {
    // Too tough to die here.
    b.max_hp = 1_000_000;
    b.hp = b.max_hp;
    let (at, mut o, mut shots) = (w.pos, Outcome::default(), 0);
    for i in 0..(secs / DT) as u32 {
        let t = i as f32 * DT;
        if i % 48 == 0 {
            shots += 1;
            match shoot(b, w, from, 100) {
                HitResult::Damaged => o.landed += 1,
                HitResult::Blocked => o.blocked += 1,
                _ => {}
            }
        }
        let ev = w.step(b, &[from]);
        let began = ev.iter().any(|e| matches!(e, BrainEvent::Telegraph { .. }));
        o.attacks += u32::from(began);
        o.covered |= b.guarding();
        if began || b.guarding() || (w.pos - at).length() > 30.0 {
            o.acted.get_or_insert(t);
        }
        if !b.far_from(w.pos, from) || w.hurts(b, from) {
            o.reached.get_or_insert(t);
        }
    }
    o.through = (b.max_hp - b.hp) / shots;
    o
}

fn ordinary() -> impl Iterator<Item = &'static EnemyDef> {
    catalog().kinds.iter().filter(|k| !k.is_boss())
}

/// Where the shooter stands: far off on the same floor, or up on a ledge nothing can climb.
const SPOTS: [(&str, V2, f32); 4] = [
    ("200 px", V2::new(200.0, 0.0), 0.0),
    ("400 px", V2::new(400.0, 0.0), 0.0),
    ("ledge 140 up", V2::new(170.0, -140.0), 140.0),
    ("ledge 200 up", V2::new(-300.0, -200.0), 200.0),
];

#[test]
fn every_kind_does_something_about_a_shooter_within_three_seconds() {
    for k in ordinary() {
        for (name, from, height) in SPOTS {
            let mut b = brain(&k.key);
            let mut w = World::new();
            if height > 0.0 {
                w.ledges.push((from.x - 40.0, from.x + 40.0, height));
            }
            let o = shoot_at(&mut b, &mut w, from, 12.0);
            println!("{:<13} {name:<13} {o:?}", k.key);
            match k.archetype {
                // No arrow touches it but while it lies there after coming up at someone.
                Archetype::Burrower => assert!(o.landed <= 2 * o.attacks, "{o:?}"),
                Archetype::Ambusher => assert_eq!(o.landed, 0, "{}", k.key),
                // A mini-boss leaves whoever stands beyond its leash alone, and goes to sleep whole
                // again: nothing is won from out there.
                Archetype::Champion if from.x.abs() >= k.ai.mini.as_ref().unwrap().leash => {
                    assert!(o.through <= 25, "{} at {name}: {o:?}", k.key);
                    for _ in 0..(12.0 / DT) as u32 {
                        w.step(&mut b, &[from]);
                    }
                    assert_eq!((b.phase, b.hp), (0, b.max_hp), "{}", k.key);
                }
                // It rises first; whom it can't get at it wards itself against.
                Archetype::Champion => {
                    let t = o.acted.unwrap_or(f32::INFINITY);
                    assert!(t <= 6.5, "{} at {name}: {o:?}", k.key);
                    assert!(
                        o.reached.is_some() || o.attacks > 0 || o.through <= 75,
                        "{} at {name}: {o:?}",
                        k.key
                    );
                }
                // One runs, one stays shut, one calls the others.
                Archetype::Rare => assert!(
                    o.acted.is_some_and(|t| t <= 3.0) || o.through <= 25,
                    "{} at {name}: {o:?}",
                    k.key
                ),
                _ => {
                    let t = o.acted.unwrap_or(f32::INFINITY);
                    assert!(t <= 3.0, "{} at {name}: {o:?}", k.key);
                    // Nothing just stands there and takes it.
                    assert!(
                        o.reached.is_some() || o.attacks > 0 || o.through <= 75,
                        "{} at {name}: {o:?}",
                        k.key
                    );
                }
            }
        }
    }
}

#[test]
fn walkers_run_a_level_shooter_down() {
    for k in [
        "shellgrub",
        "stonehorn",
        "driplurk",
        "anvilback",
        "ballastback",
        "oarsman",
        "cairnwarden",
    ] {
        let mut b = brain(k);
        let o = shoot_at(&mut b, &mut World::new(), V2::new(400.0, 0.0), 9.0);
        assert!(o.reached.is_some(), "{k}: {o:?}");
        assert!(!o.covered, "{k}: it gets there, no need for cover");
    }
}

#[test]
fn who_can_leap_reaches_a_ledge_and_a_far_side() {
    for (k, up) in [("shellgrub", 64.0), ("driplurk", 100.0)] {
        assert!(brain(k).def.ai.rouse.leap >= up);
        let mut w = World::new();
        w.ledges.push((150.0, 250.0, up));
        let mut b = brain(k);
        let from = V2::new(200.0, -up);
        let o = shoot_at(&mut b, &mut w, from, 8.0);
        assert!(o.reached.is_some(), "{k}: {o:?}");
        assert!((w.pos.y + up).abs() < 1.0, "{k} is up there: {:?}", w.pos);

        let mut w = World::new();
        w.pit = Some((60.0, 130.0));
        let mut b = brain(k);
        let from = V2::new(164.0, 0.0);
        let mut over = false;
        for i in 0..240 {
            if i % 48 == 0 {
                shoot(&mut b, &w, from, 1);
            }
            w.step(&mut b, &[from]);
            over |= w.on_floor && w.pos.x > 130.0;
        }
        assert!(over, "{k}: {:?}", w.pos);
    }
}

#[test]
fn a_leap_is_telegraphed_and_survives_a_hand_over() {
    let mut w = World::new();
    w.ledges.push((150.0, 250.0, 64.0));
    let from = V2::new(200.0, -64.0);
    let mut b = brain("shellgrub");
    let mut wind = 0;
    for i in 0..600 {
        if i % 48 == 0 {
            shoot(&mut b, &w, from, 0);
        }
        w.step(&mut b, &[from]);
        if b.phase == LEAP {
            wind += u32::from(b.mode == Mode::Windup);
            // A new authority every other tick.
            let mut next = brain("shellgrub");
            next.facing = b.facing;
            next.restore(&b.wire());
            assert!(next.roused());
            b = next;
            b.max_hp = 1_000_000;
            b.hp = b.max_hp;
        }
        if w.pos.y < -63.0 && w.on_floor {
            assert!(wind as f32 * DT >= 0.35, "{wind} ticks of wind-up");
            return;
        }
    }
    panic!("never got up: {:?}", w.pos);
}

#[test]
fn cover_softens_far_shots_only_and_shows_on_every_client() {
    let from = V2::new(170.0, -140.0);
    let mut w = World::new();
    let mut b = brain("oarsman");
    b.max_hp = 10_000;
    b.hp = b.max_hp;
    let mut t = 0;
    while !b.guarding() {
        if t % 48 == 0 {
            shoot(&mut b, &w, from, 1);
        }
        w.step(&mut b, &[from]);
        t += 1;
        assert!(t < 180, "takes cover within 3 s");
    }
    let mut puppet = brain("oarsman");
    puppet.restore(&b.wire());
    assert!(puppet.guarding() && puppet.phase == COVER);
    assert_eq!(puppet.shot_damage(100, w.pos, from), 25);
    let near = w.pos + V2::new(60.0, 0.0);
    assert_eq!(puppet.shot_damage(100, w.pos, near), 100);
    // It backs away from him, and opens up again later.
    let at = w.pos.x;
    let mut open = false;
    for _ in 0..300 {
        w.step(&mut b, &[from]);
        open |= !b.guarding();
    }
    assert!(at - w.pos.x > 40.0 && open, "{at} -> {}", w.pos.x);
    // Left alone it calms down.
    for _ in 0..600 {
        w.step(&mut b, &[]);
    }
    assert!(!b.roused() && b.phase == 0 && b.wire().meter == 0);
}

#[test]
fn casters_answer_at_a_longer_reach() {
    for (k, from) in [
        ("bloomspitter", V2::new(400.0, 0.0)),
        ("bloomspitter", V2::new(250.0, -200.0)),
        ("cinderpot", V2::new(-400.0, 0.0)),
        ("inkcuttle", V2::new(400.0, 0.0)),
        ("ferrymaster", V2::new(350.0, 0.0)),
        ("ferrymaster", V2::new(200.0, -150.0)),
        ("hushpiper", V2::new(400.0, 0.0)),
        ("reelhook", V2::new(120.0, -110.0)),
    ] {
        let mut b = brain(k);
        let mut w = World::new();
        assert!(w.step(&mut b, &[from]).is_empty(), "{k}: calm at first");
        let o = shoot_at(&mut b, &mut w, from, 6.0);
        assert!(o.attacks > 0, "{k}: {o:?}");
        if k != "hushpiper" {
            assert!(o.reached.is_some(), "{k}: {o:?}");
        }
    }
}

#[test]
fn what_hides_or_sleeps_cannot_be_sniped() {
    let far = V2::new(300.0, 0.0);
    let w = World::new();
    // Under the floor.
    let mut b = brain("slagworm");
    assert!(!b.shootable(w.pos, far));
    assert_eq!(shoot(&mut b, &w, far, 10), HitResult::Ignored);
    // A lantern: from afar the glass turns shots; up close it is as ever.
    let mut b = brain("wicklure");
    assert!(!b.shows_itself());
    assert_eq!(shoot(&mut b, &w, far, 10), HitResult::Blocked);
    let near = V2::new(80.0, 0.0);
    assert_eq!(shoot(&mut b, &w, near, 10), HitResult::Damaged);
    // Minions nobody woke.
    let mut b = brain("hushmote");
    b.make_summon_only();
    assert!(!b.shootable(w.pos, far));
    assert_eq!(shoot(&mut b, &w, far, 10), HitResult::Ignored);
    // On the ceiling: hidden from aim assist, but an arrow knocks it down and wakes it.
    let mut b = brain("driplurk");
    b.set_ceiling(Some(V2::new(0.0, -120.0)));
    assert!(!b.shows_itself() && b.shootable(w.pos, far));
    assert_eq!(shoot(&mut b, &w, far, 10), HitResult::Damaged);
    assert!(b.mode == Mode::Fall && b.roused());
    // Bosses: neither asleep nor during their roar.
    for k in catalog().kinds.iter().filter(|k| k.is_boss()) {
        let mut b = brain(&k.key);
        let beyond = V2::new(k.ai.boss.trigger_range + 60.0, 0.0);
        assert_eq!(shoot(&mut b, &w, beyond, 10), HitResult::Ignored);
        assert_eq!((b.phase, b.hp), (0, b.max_hp), "{}: still asleep", k.key);
        World::new().step(&mut b, &[V2::new(200.0, 0.0)]);
        assert_eq!(b.mode, Mode::Intro);
        assert_eq!(shoot(&mut b, &w, far, 10), HitResult::Ignored);
        assert_eq!(b.hp, b.max_hp);
        b.mode = Mode::Idle;
        assert_eq!(shoot(&mut b, &w, far, 10), HitResult::Damaged);
    }
}

#[test]
fn armour_against_shots_goes_by_their_flight() {
    let feet = V2::ZERO;
    let far = V2::new(-200.0, 0.0);
    let flat = V2::new(140.0, 10.0);
    let up = V2::new(100.0, -90.0);
    let falling = V2::new(90.0, 180.0);
    let mut b = brain("anvilback");
    b.facing = -1;
    assert!(b.blocks_shot(flat, feet, far) && b.blocks_shot(up, feet, far));
    assert!(
        !b.blocks_shot(falling, feet, far),
        "a lob goes over the slab"
    );
    b.facing = 1;
    assert!(!b.blocks_shot(flat, feet, far), "from behind");
    // Linked wardens turn everything flat, not what falls.
    let mut b = brain("cairnwarden");
    b.r = 1;
    assert!(b.linked());
    for f in [-1, 1] {
        b.facing = f;
        assert!(b.blocks_shot(flat, feet, far));
        assert!(!b.blocks_shot(falling, feet, far));
    }
    // Only someone right above stops a rolling shell.
    let mut b = brain("ballastback");
    (b.mode, b.n) = (Mode::Attack, AttackId::Roll);
    assert_eq!(b.take_shot(5, falling, feet, far), HitResult::Blocked);
    assert!(roller::rolling(&b));
    let over = V2::new(0.0, -50.0);
    assert_eq!(b.take_shot(5, falling, feet, over), HitResult::Damaged);
    assert_eq!(b.mode, Mode::Stunned);
}

#[test]
fn no_slash_is_a_far_hit() {
    use crate::logic::movement::MoveParams;
    // Longest side slash the controller allows, charged, from the feet's middle.
    let reach = 2.0 + 30.0 * 2.0 * MoveParams::default().heavy_reach;
    assert!(reach + 5.0 < FAR, "{reach}");
    assert_eq!(RANGED_LOOKS.count(), 24);
}

/// Up close `take_shot` is `take_hit_from`, and being roused stays away for good: the same
/// fight, tick for tick.
#[test]
fn close_hits_behave_exactly_as_before() {
    for k in &catalog().kinds {
        for seed in 0..6u32 {
            let (mut a, mut b) = (brain(&k.key), brain(&k.key));
            let (mut wa, mut wb) = (World::new(), World::new());
            for i in 0..2400u32 {
                let r = defs::mix(seed * 9973 + i / 40);
                let away = 30.0 + (r % 50) as f32;
                let side = if r & 1024 == 0 { 1.0 } else { -1.0 };
                let up = if r & 2048 == 0 { 0.0 } else { -40.0 };
                let me = V2::new(wa.pos.x + side * away, up);
                if i % 25 == 0 && !a.far_from(wa.pos, me) {
                    let knock = V2::new(-side * 140.0, -60.0);
                    let hit = a.take_hit_from(7, knock);
                    assert_eq!(hit, b.take_shot(7, knock, wb.pos, me));
                }
                assert_eq!(wa.step(&mut a, &[me]), wb.step(&mut b, &[me]));
                assert_eq!((a.wire(), a.hp, a.facing), (b.wire(), b.hp, b.facing));
                assert_eq!((wa.pos, wa.vel), (wb.pos, wb.vel));
                assert!(!b.roused() && b.sight() == k.aggro && b.reach() == k.ai.range);
                assert!(b.chase_speed() == k.chase_speed && !b.guarding());
                assert!(!b.is_ordinary() || (b.phase, b.wire().meter) == (0, 0));
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Bosses in their arenas
// ---------------------------------------------------------------------------------------------

/// A boss in phase `phase` shot from `from` for a minute; how often it hurts a shooter who
/// never moves (at most once a second), and whether it still fights at the end.
fn boss_minute(key: &str, phase: u8, from: V2, walls: (f32, f32), shot: bool) -> (u32, bool) {
    let mut b = brain(key);
    let mut w = World::new();
    w.walls = walls;
    if from.y < 0.0 {
        w.ledges.push((from.x - 40.0, from.x + 40.0, -from.y));
    }
    b.phase = phase;
    b.max_hp = 1_000_000;
    b.hp = match phase {
        1 => b.max_hp,
        2 => b.max_hp / 2,
        _ => b.max_hp / 4,
    };
    let (mut hits, mut quiet) = (0, 0);
    for i in 0..3600 {
        if shot && i % 60 == 0 {
            shoot(&mut b, &w, from, 1);
        }
        w.step(&mut b, &[from]);
        quiet -= 1;
        if quiet <= 0 && w.hurts(&b, from) {
            hits += 1;
            quiet = 60;
        }
    }
    (hits, b.fight_active())
}

/// The safest ranged spots of the real arenas (zone files), relative to the boss's home:
/// far corners, side ledges, top ledges.
const ARENAS: [(&str, (f32, f32), [V2; 4]); 5] = [
    (
        "colossus",
        (-248.0, 344.0),
        [
            V2::new(330.0, 0.0),
            V2::new(-200.0, -96.0),
            V2::new(190.0, -96.0),
            V2::new(90.0, -160.0),
        ],
    ),
    (
        "kilnwraith",
        (-328.0, 392.0),
        [
            V2::new(-310.0, 0.0),
            V2::new(-200.0, -128.0),
            V2::new(180.0, -128.0),
            V2::new(0.0, -208.0),
        ],
    ),
    (
        "soughmother",
        (-376.0, 376.0),
        [
            V2::new(340.0, 0.0),
            V2::new(-290.0, -160.0),
            V2::new(230.0, -160.0),
            V2::new(-30.0, -256.0),
        ],
    ),
    (
        "falselight",
        (-296.0, 296.0),
        [
            V2::new(280.0, 0.0),
            V2::new(-180.0, -96.0),
            V2::new(180.0, -96.0),
            V2::new(20.0, -144.0),
        ],
    ),
    (
        "counterpoise",
        (-344.0, 344.0),
        [
            V2::new(330.0, 0.0),
            V2::new(-260.0, -48.0),
            V2::new(-310.0, -96.0),
            V2::new(300.0, -96.0),
        ],
    ),
];

#[test]
fn no_boss_has_a_safe_spot_for_a_shooter() {
    for (key, walls, spots) in ARENAS {
        for from in spots {
            for phase in 1..=3 {
                let (before, _) = boss_minute(key, phase, from, walls, false);
                let (hits, fights) = boss_minute(key, phase, from, walls, true);
                println!(
                    "{key:<12} ({:>4}, {:>4}) phase {phase}: {before:>2} -> {hits:>2} hits a minute",
                    from.x, from.y
                );
                assert!(fights, "{key} {from:?}: no reset while it is being shot");
                assert!(hits >= 4, "{key} {from:?} phase {phase}: {hits}");
            }
        }
    }
}

#[test]
fn bosses_only_change_their_ways_when_kept_at_range() {
    let pick = |key: &str, from: V2, shot: bool, friend: Option<V2>| {
        let mut b = brain(key);
        b.phase = 1;
        b.max_hp = 1_000_000;
        b.hp = b.max_hp;
        let mut w = World::new();
        w.ledges.push((from.x - 40.0, from.x + 40.0, -from.y));
        let mut seen = Vec::new();
        for i in 0..1800 {
            if shot && i % 60 == 0 {
                shoot(&mut b, &w, from, 1);
            }
            let mut targets = vec![from];
            targets.extend(friend.map(|f| w.pos + f));
            for e in w.step(&mut b, &targets) {
                if let BrainEvent::Telegraph { attack, secs, .. } = e {
                    assert!(secs >= 0.35);
                    seen.push(attack);
                }
            }
        }
        seen
    };
    let up = V2::new(190.0, -150.0);
    let slams = |v: &[AttackId]| v.contains(&AttackId::Slam);
    assert!(slams(&pick("colossus", up, false, None)), "nobody shoots");
    let friend = Some(V2::new(50.0, 0.0));
    let busy = pick("colossus", up, true, friend);
    assert!(!busy.contains(&AttackId::Shards), "a friend in melee");
    let alone = pick("colossus", up, true, None);
    assert!(alone.contains(&AttackId::Shards) && alone.contains(&AttackId::Volley));
    let level = pick("colossus", V2::new(300.0, 0.0), true, None);
    assert!(!level.contains(&AttackId::Shards), "waves get there");
}

/// Light shots stagger a boss by their share of a blow: two arrows are one.
#[test]
fn arrows_count_half_towards_a_stagger() {
    let hits = |pct: u8| {
        let mut b = brain("colossus");
        let def = b.def;
        b.phase = 1;
        b.mode = Mode::Idle;
        let mut n = 0;
        while b.mode != Mode::Stunned {
            b.blow_pct = pct;
            b.take_hit_from(1, V2::ZERO);
            n += 1;
            assert!(n < 200);
        }
        (n, def.ai.boss.stagger_hits)
    };
    let (blows, need) = hits(100);
    assert_eq!(blows, i32::from(need));
    let bow = super::super::ranged::ranged(crate::logic::stats::WeaponClass::Bow).unwrap();
    let (arrows, _) = hits(bow.stagger_pct);
    assert!(
        (blows * 3 / 2..=blows * 5 / 2).contains(&arrows),
        "{arrows}"
    );
}

#[test]
fn aim_assist_leaves_sleeping_mini_bosses_alone() {
    for k in catalog().kinds.iter() {
        let mut b = EnemyBrain::new(k, V2::ZERO, 1);
        if k.archetype != Archetype::Champion {
            assert_eq!(b.draws_aim(), b.shows_itself(), "{}", k.key);
            continue;
        }
        assert!(b.shows_itself() && !b.draws_aim(), "{}", k.key);
        b.take_hit_from(1, V2::new(40.0, 0.0));
        assert!(b.draws_aim(), "{}", k.key);
    }
}
