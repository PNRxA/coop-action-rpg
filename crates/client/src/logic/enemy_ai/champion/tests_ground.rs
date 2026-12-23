//! Every mini-boss on real ground (walls, a step, a ledge above, a lower floor): nobody finds a spot
//! where it does nothing about them, and nothing takes it where it can't come back from.

use super::super::tests_rare::World;
use super::super::*;
use super::reach::{homeward, reaches};
use super::*;
use crate::logic::level::Level;
use crate::logic::projectile::{Projectile, Step};
use crate::logic::zone::TILE;

const DT: f32 = 1.0 / 60.0;
const SIDE: V2 = V2 { x: 40.0, y: 0.0 };

fn champions() -> impl Iterator<Item = &'static EnemyDef> {
    let all = catalog().kinds.iter();
    all.filter(|k| k.archetype == Archetype::Champion)
}

/// A room 840 px wide under a high roof: its own floor at 0 from -400 to 240 with a step of one tile
/// at 120, a ledge 64 px up on the left, a floor 120 px further down on the right.
fn cellar() -> World {
    let mut w = World::new(&[(-400.0, 240.0, 0.0), (240.0, 440.0, 120.0)]);
    w.solids.push(Rect::new(120.0, -16.0, 16.0, 16.0));
    w.solids.push(Rect::new(-200.0, -64.0, 80.0, 16.0));
    w.solids.push(Rect::new(-420.0, -260.0, 880.0, 20.0));
    for x in [-420.0, 440.0] {
        w.solids.push(Rect::new(x, -260.0, 20.0, 660.0));
    }
    w
}

/// Its place in there.
fn home(d: &EnemyDef) -> V2 {
    V2::new(0.0, if d.flies() { -76.0 } else { 0.0 })
}

fn sense<'a>(w: &'a World, targets: &'a [V2]) -> Sense<'a> {
    let mut s = Sense::new(DT, w.pos, targets);
    s.on_floor = w.on_floor;
    s.footing = Some(Footing {
        solids: &w.solids,
        platforms: &w.platforms,
        gates: &[],
        span: w.span,
    });
    s
}

/// One of them, struck awake, and what it has in the air.
struct Fight {
    w: World,
    b: EnemyBrain,
    shots: Vec<Projectile>,
}

impl Fight {
    fn new(d: &'static EnemyDef, w: World, home: V2) -> Self {
        let mut f = Self {
            w,
            b: EnemyBrain::new(d, home, 20),
            shots: Vec::new(),
        };
        f.w.pos = home;
        f.w.on_floor = !d.flies();
        f.b.max_hp = 100_000;
        f.b.hp = f.b.max_hp;
        f.b.take_hit_from(1, SIDE);
        f
    }

    fn step(&mut self, targets: &[V2]) -> Vec<BrainEvent> {
        let ev = self.w.step(&mut self.b, targets);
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
        let rock = &self.w.solids;
        self.shots.retain_mut(|p| p.step(DT, rock) == Step::Flying);
        ev
    }

    /// Something of it touches somebody standing at `at`.
    fn touches(&self, at: V2) -> bool {
        let me = Rect::from_feet(at, 10.0, 26.0);
        let (b, pos) = (&self.b, self.w.pos);
        let ring = burst(b, pos).is_some_and(|(c, r)| {
            let near = V2::new(
                c.x.clamp(me.pos.x, me.pos.x + me.size.x),
                c.y.clamp(me.pos.y, me.pos.y + me.size.y),
            );
            (near - c).length() < r
        });
        ring || self
            .shots
            .iter()
            .any(|p| p.live() && p.rect().intersects(&me))
            || (b.contact_damage().is_some() && b.contact_rect(pos).intersects(&me))
            || b.strike(pos).is_some_and(|s| s.0.intersects(&me))
    }

    /// Whether the move it winds up can touch somebody at `t`.
    fn means(&self, t: V2) -> bool {
        let targets = [t];
        current(&self.b).is_some_and(|m| reaches(&self.b, &sense(&self.w, &targets), m, t))
    }

    fn at_home(&self) -> bool {
        homeward(&self.b, &sense(&self.w, &[]), self.w.pos)
    }

    /// Left alone: until it sleeps in its place, whole.
    fn rests(&mut self, who: &str) {
        for _ in 0..(40.0 / DT) as u32 {
            self.step(&[]);
            let d = self.w.pos - self.b.home;
            if asleep(&self.b) && d.x.abs() < 12.0 && d.y.abs() < 6.0 {
                assert_eq!(self.b.hp, self.b.max_hp, "{who}");
                return;
            }
        }
        panic!("{who}: {:?} at {:?}", self.b.mode, self.w.pos);
    }
}

/// What the opponent does all the while.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Way {
    Stands,
    Hops,
    Paces,
}

fn moved(at: V2, way: Way, t: f32) -> V2 {
    match way {
        Way::Stands => at,
        Way::Hops => {
            // (A jump of 48 px every second.)
            let u = (t % 1.0) / 0.65;
            let up = if u < 1.0 { 192.0 * u * (1.0 - u) } else { 0.0 };
            at - V2::new(0.0, up)
        }
        Way::Paces => at + V2::new(8.0 * (t * 3.0).sin(), 0.0),
    }
}

#[test]
fn nobody_has_a_spot_none_of_them_answers() {
    const SPOTS: [(f32, f32); 12] = [
        (40.0, 0.0),
        (100.0, 0.0),
        (128.0, -16.0),
        (170.0, 0.0),
        (230.0, 0.0),
        (-60.0, 0.0),
        (-160.0, 0.0),
        (-160.0, -64.0),
        (-125.0, -64.0),
        (-290.0, 0.0),
        (250.0, 120.0),
        (290.0, 120.0),
    ];
    let mut bad = Vec::new();
    for d in champions() {
        for (i, (x, y)) in SPOTS.into_iter().enumerate() {
            let at = V2::new(x, y);
            let way = [Way::Stands, Way::Hops, Way::Paces][i % 3];
            bad.extend(meets(d, cellar(), home(d), at, way, 60.0));
            if way != Way::Stands {
                bad.extend(meets(d, cellar(), home(d), at, Way::Stands, 60.0));
            }
        }
    }
    assert!(bad.is_empty(), "{}:\n{}", bad.len(), bad.join("\n"));
}

/// An archer at `at` for `secs`: what is wrong with how it answers them. Then it is left alone.
fn meets(d: &'static EnemyDef, w: World, home: V2, at: V2, way: Way, secs: f32) -> Vec<String> {
    let who = format!("{} against {way:?} at {at:?} (home {home:?})", d.key);
    let mut bad = Vec::new();
    let mut f = Fight::new(d, w, home);
    // Seconds without an answer, and off its floor; the longest of the first.
    let (mut idle, mut out, mut most) = (0.0f32, 0.0f32, 0.0f32);
    let (mut touched, mut least) = (false, f.b.hp);
    for i in 0..(secs / DT) as u32 {
        let t = moved(at, way, i as f32 * DT);
        if i % 48 == 0 {
            f.b.take_shot(1000, (f.w.pos - t).normalized() * 40.0, f.w.pos, t);
        }
        let ev = f.step(&[t]);
        let began = ev.iter().any(|e| matches!(e, BrainEvent::Telegraph { .. }));
        let hit = f.touches(t);
        touched |= hit;
        least = least.min(f.b.hp);
        let busy = f.b.mode == Mode::Stunned;
        if warded(&f.b) || asleep(&f.b) || hit || busy || began && f.means(t) {
            idle = 0.0;
        }
        idle += DT;
        most = most.max(idle);
        out = if f.at_home() { 0.0 } else { out + DT };
        if out > 5.0 {
            bad.push(format!("{who}: astray at {:?}", f.w.pos));
            break;
        }
    }
    if most > 9.0 {
        bad.push(format!("{who}: {most:.1} s without an answer"));
    }
    if !touched && least < f.b.max_hp * 7 / 10 {
        bad.push(format!("{who}: killed for free, down to {least}"));
    }
    f.rests(&who);
    bad
}

/// The same where they really live: against somebody on every floor round their place.
#[test]
fn at_home_too_nobody_has_such_a_spot() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
    let world = crate::logic::world::WorldDef::load_dir(&dir).unwrap();
    let (mut bad, mut met) = (Vec::new(), 0);
    for z in world.zones.values() {
        let Some((key, home)) = &z.miniboss else {
            continue;
        };
        let d = catalog().by_name(key).unwrap();
        let level = Level::from_zone(z);
        let near = |r: &&Rect| {
            let (a, b) = (r.pos, r.pos + r.size);
            a.x < home.x + 700.0
                && b.x > home.x - 700.0
                && a.y < home.y + 800.0
                && b.y > home.y - 600.0
        };
        let ground = || {
            let mut w = World::new(&[]);
            w.span = (TILE, level.pixel_size().x - TILE);
            w.solids = level.solids.iter().filter(near).copied().collect();
            w.platforms = level.platforms.iter().filter(near).copied().collect();
            w
        };
        let f = ground();
        let targets = [];
        let s = sense(&f, &targets);
        let footing = s.footing.unwrap();
        let mut spots = Vec::new();
        for x in (-280..=280).step_by(40) {
            for y in (-280..=280).step_by(16) {
                let p = V2::new(home.x + x as f32, home.y + y as f32);
                let p = V2::new(p.x, (p.y / TILE).round() * TILE);
                if footing.holds(p, V2::new(10.0, 26.0)) {
                    spots.push(p);
                }
            }
        }
        for at in spots.into_iter().step_by(4) {
            met += 1;
            bad.extend(meets(d, ground(), *home, at, Way::Stands, 40.0));
        }
    }
    assert!(met > 150, "{met}");
    assert!(bad.is_empty(), "{}:\n{}", bad.len(), bad.join("\n"));
}

/// Awake in a cellar, at `at`, ready for its next move.
fn risen(key: &str, w: World, home: V2, t: V2) -> Fight {
    let mut f = Fight::new(catalog().by_name(key).unwrap(), w, home);
    while f.b.mode == Mode::Intro {
        f.step(&[t]);
    }
    f
}

/// Steps until `done`, `secs` at most.
#[track_caller]
fn until(f: &mut Fight, t: V2, secs: f32, done: impl Fn(&Fight) -> bool) {
    for _ in 0..(secs / DT) as u32 {
        if done(f) {
            return;
        }
        f.step(&[t]);
    }
    panic!("{}: {:?} at {:?}", f.b.def.key, f.b.mode, f.w.pos);
}

#[test]
fn wickweaver_gets_out_from_under_a_ledge() {
    // (As in the Hollow Drop: asleep under a rock, somebody on a ledge level with it.)
    let mut w = World::new(&[(-200.0, 400.0, 48.0)]);
    w.solids.push(Rect::new(-200.0, -80.0, 272.0, 48.0));
    w.solids.push(Rect::new(120.0, -64.0, 48.0, 16.0));
    let t = V2::new(144.0, -64.0);
    let mut f = risen("wickweaver", w, V2::ZERO, t);
    until(&mut f, t, 6.0, |f| f.b.mode == Mode::Windup || warded(&f.b));
}

#[test]
fn low_blows_are_not_wasted_on_whoever_stands_above() {
    // (Over the Cracked Bell's wall, 80 px up; under the ledges of the cistern and the nook.)
    for (key, up) in [("clapper", 80.0), ("eavesdrop", 96.0), ("tollbar", 70.0)] {
        let mut w = World::new(&[(-400.0, 100.0, 0.0), (100.0, 300.0, -up)]);
        w.solids.push(Rect::new(-420.0, -200.0, 20.0, 600.0));
        let t = V2::new(112.0, -up);
        let mut f = risen(key, w, V2::ZERO, t);
        let mut ward = false;
        for i in 0..(14.0 / DT) as u32 {
            if i % 48 == 0 {
                f.b.take_shot(100, V2::new(-5.0, 40.0), f.w.pos, t);
            }
            for e in f.step(&[t]) {
                if let BrainEvent::Telegraph { attack, .. } = e {
                    assert_ne!(attack, AttackId::Own, "{key}");
                }
            }
            ward |= f.b.guarding();
        }
        // (The others lob or shoot at them.)
        if key == "clapper" {
            assert!(ward, "{key}");
        }
    }
}

#[test]
fn a_ward_counts_from_any_side_and_nothing_trips_it() {
    let t = V2::new(112.0, -80.0);
    let mut w = World::new(&[(-400.0, 100.0, 0.0), (100.0, 300.0, -80.0)]);
    w.solids.push(Rect::new(-420.0, -200.0, 20.0, 600.0));
    let mut f = risen("clapper", w, V2::ZERO, t);
    until(&mut f, t, 12.0, |f| warded(&f.b));
    let down = V2::new(0.0, 60.0);
    let hp = f.b.hp;
    // (On the crown, from close above: a stun and all of it, were it not for the ward.)
    f.b.take_hit_from(100, down);
    f.b.take_shot(100, down, f.w.pos, t);
    assert_eq!((hp - f.b.hp, f.b.mode), (50, Mode::Chase));
    // It gives up in the end, and is whole again.
    until(&mut f, t, 14.0, |f| asleep(&f.b));
    assert_eq!(f.b.hp, f.b.max_hp);
}

#[test]
fn whoever_is_in_reach_is_struck_while_another_hides() {
    let mut f = risen("clapper", cellar(), V2::ZERO, V2::new(-160.0, -64.0));
    let both = [V2::new(-60.0, -64.0), V2::new(120.0 - 24.0, 0.0)];
    f.w.pos.x = 0.0;
    let mut struck = false;
    for _ in 0..(20.0 / DT) as u32 {
        f.step(&both);
        assert!(!warded(&f.b));
        struck |= f.touches(both[1]);
    }
    assert!(struck);
}

#[test]
fn a_rooted_one_reaches_as_far_as_its_fight_goes() {
    for d in champions() {
        let m = d.ai.mini.as_ref().unwrap();
        let far = |x: &MoveDef| x.pattern != Pattern::Own && x.range[1] >= m.leash;
        assert!(!m.rooted || m.moves.iter().any(far), "{}", d.key);
    }
}

#[test]
fn nobody_leaps_where_there_is_no_way_back() {
    // A shelf, a gap, a platform beyond it; far below the common way.
    let shelf = || {
        World::new(&[
            (-120.0, 120.0, 0.0),
            (180.0, 230.0, 32.0),
            (230.0, 400.0, 150.0),
        ])
    };
    for key in ["standard", "strongbox", "clapper", "eavesdrop"] {
        for t in [
            V2::new(200.0, 32.0),
            V2::new(150.0, 0.0),
            V2::new(260.0, 150.0),
        ] {
            let mut f = risen(key, shelf(), V2::ZERO, t);
            for _ in 0..(12.0 / DT) as u32 {
                for e in f.step(&[t]) {
                    if let BrainEvent::Telegraph { attack, .. } = e {
                        assert_ne!(attack, AttackId::Vault, "{key} at {t:?}");
                    }
                }
                assert!(f.at_home(), "{key} at {:?}", f.w.pos);
            }
            f.rests(key);
        }
    }
}

#[test]
fn one_that_ended_up_elsewhere_is_put_back() {
    for d in champions() {
        if d.ai.mini.as_ref().unwrap().rooted {
            continue;
        }
        // Awake on the lower floor, its opponent beside it: back home, and the fight goes on.
        let mut f = risen(&d.key, cellar(), home(d), V2::new(60.0, 0.0));
        f.w.solids.push(Rect::new(236.0, -240.0, 8.0, 360.0));
        let t = V2::new(290.0, 120.0);
        (f.b.mode, f.b.t) = (Mode::Chase, 0.0);
        f.w.pos = V2::new(340.0, 120.0);
        until(&mut f, t, 12.0, |f| f.at_home());
        assert!(engaged(&f.b), "{}", d.key);
        // Asleep there: the same.
        f.w.pos = V2::new(340.0, 120.0);
        f.b.mode = Mode::Chase;
        f.rests(&d.key);
    }
}

#[test]
fn the_snuffer_steps_through_no_floor() {
    // (The loft of the Glimmerdeep Hall, and the room under it.)
    let mut w = World::new(&[(-150.0, 400.0, 112.0)]);
    w.solids.push(Rect::new(-60.0, 0.0, 460.0, 16.0));
    let t = V2::new(150.0, 112.0);
    let mut f = risen("snuffer", w, V2::new(120.0, 0.0), t);
    f.b.mini.a = 5.0;
    f.b.meter = 50;
    for _ in 0..(8.0 / DT) as u32 {
        f.step(&[V2::new(-40.0, 112.0)]);
        assert!(f.w.pos.y.abs() < 1.0, "{:?}", f.w.pos);
    }
}

#[test]
fn no_banner_string_or_rail_keeps_the_ward_off() {
    for (key, home) in [
        ("gantry", V2::new(0.0, -90.0)),
        ("kiteabbot", V2::new(0.0, -90.0)),
        ("standard", V2::ZERO),
    ] {
        // Its floor, and a pit right beside it where nothing of it gets.
        let mut w = World::new(&[(-300.0, 60.0, 0.0), (60.0, 280.0, 170.0)]);
        w.span = (-300.0, 280.0);
        let mut f = risen(key, w, home, V2::new(-40.0, 0.0));
        if key == "standard" {
            until(&mut f, V2::new(-40.0, 0.0), 40.0, |f| {
                own_middle::planted(&f.b).is_some() && f.b.mode == Mode::Chase
            });
        }
        let t = V2::new(200.0, 170.0);
        until(&mut f, t, 14.0, |f| warded(&f.b));
        until(&mut f, V2::new(-40.0, 0.0), 12.0, |f| {
            f.b.mode == Mode::Windup
        });
        assert!(!warded(&f.b), "{key}");
    }
}

#[test]
fn the_gantry_rises_before_it_goes_in_under_a_floor() {
    // (The crane shed: its deck ends at 0, the open hall is left of it, and goes on underneath.)
    let mut w = World::new(&[(-300.0, 200.0, 180.0)]);
    w.solids.push(Rect::new(0.0, 0.0, 200.0, 32.0));
    let home = V2::new(100.0, -70.0);
    let t = V2::new(80.0, 180.0);
    let mut f = risen("gantry", w, home, V2::new(60.0, 0.0));
    f.w.pos = V2::new(-40.0, 100.0);
    (f.b.mode, f.b.t, f.b.cd) = (Mode::Chase, 0.0, 0.0);
    while f.w.pos.y > -58.0 {
        f.step(&[t]);
        assert!((f.w.pos.x + 40.0).abs() < 4.0, "{:?}", f.w.pos);
    }
    until(&mut f, V2::new(60.0, 0.0), 6.0, |f| {
        f.b.mode == Mode::Windup
    });
    // And asleep in there it finds its way home.
    f.w.pos = V2::new(60.0, 100.0);
    f.rests("gantry");
}
