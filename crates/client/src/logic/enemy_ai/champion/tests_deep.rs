//! What only the mini-bosses of the Slackwater and the Plumbless have: it does what its line in
//! docs/MINIBOSSES.md says, a puppet shows the same, and there is an answer to it.

use super::super::tests_rare::World;
use super::super::*;
use super::own_deep::{anchor, gates_open, lean, overhead, pivot, statues, tide};
use super::*;

const SIDE: V2 = V2 { x: 40.0, y: 0.0 };

/// A hall 800 px wide with its ceiling `high` px over the floor.
fn hall(high: f32) -> World {
    let mut w = World::new(&[(-400.0, 400.0, 0.0)]);
    w.solids.push(Rect::new(-400.0, -high - 64.0, 800.0, 64.0));
    w
}

fn awake(key: &str, w: &mut World, t: V2) -> EnemyBrain {
    let mut b = EnemyBrain::new(catalog().by_name(key).unwrap(), V2::ZERO, 20);
    b.take_hit_from(1, SIDE);
    while b.mode == Mode::Intro {
        tick(w, &mut b, t);
    }
    b
}

/// One tick; what a puppet makes of the state it leaves must be the same.
fn tick(w: &mut World, b: &mut EnemyBrain, t: V2) -> Vec<BrainEvent> {
    let ev = w.step(b, &[t]);
    let mut c = EnemyBrain::new(b.def, b.home, b.level);
    c.hp = b.hp;
    c.facing = b.facing;
    c.restore(&b.wire());
    let key = &b.def.key;
    assert_eq!(danger(&c, w.pos), danger(b, w.pos), "{key}");
    assert_eq!(c.strike(w.pos), b.strike(w.pos), "{key}");
    assert_eq!(c.contact_damage(), b.contact_damage(), "{key}");
    assert_eq!(c.sprite_anim(w.vel), b.sprite_anim(w.vel), "{key}");
    assert_eq!(posture(&c), posture(b), "{key}");
    assert_eq!(c.vulnerable(), b.vulnerable(), "{key}");
    assert_eq!(c.worth(100, SIDE), b.worth(100, SIDE), "{key}");
    assert_eq!(statues(&c), statues(b), "{key}");
    assert_eq!(anchor(&c, w.pos), anchor(b, w.pos), "{key}");
    assert_eq!(pivot(&c), pivot(b), "{key}");
    assert_eq!((tide(&c), lean(&c)), (tide(b), lean(b)), "{key}");
    ev
}

/// Until its own move winds up.
fn until_own(w: &mut World, b: &mut EnemyBrain, t: V2) {
    for _ in 0..60 * 60 {
        tick(w, b, t);
        if b.mode == Mode::Windup && b.n == AttackId::Own {
            return;
        }
    }
    panic!("{} never makes its own move", b.def.key);
}

fn live(b: &EnemyBrain) -> bool {
    b.mode == Mode::Attack && b.n == AttackId::Own
}

/// Somebody standing (or in the air) at `feet`.
fn body(feet: V2) -> Rect {
    Rect::from_feet(feet, 10.0, 24.0)
}

#[test]
fn the_widow_steps_out_of_the_statue_that_cracks() {
    let mut w = hall(200.0);
    let t = V2::new(60.0, 0.0);
    let mut b = awake("saltwidow", &mut w, t);
    assert_eq!(statues(&b).iter().flatten().count(), 2);
    for _ in 0..4 {
        until_own(&mut w, &mut b, t);
        let (from, to) = (w.pos, b.aim);
        assert!(statues(&b).contains(&Some(to)), "by one of them");
        assert!((to - from).length() >= 40.0);
        // The mark is round the statue, not round her, for as long as it cracks.
        let [Danger::Box(r)] = danger(&b, w.pos)[..] else {
            panic!("{:?}", danger(&b, w.pos));
        };
        assert!(r.intersects(&body(to)) && r.intersects(&body(to - V2::new(30.0, 0.0))));
        assert!(b.t >= 0.75);
        while !live(&b) {
            tick(&mut w, &mut b, t);
            assert!(b.strike(w.pos).is_none());
        }
        tick(&mut w, &mut b, t);
        assert!((w.pos - to).length() < 3.0, "she is there: {:?}", w.pos);
        let (hit, ..) = b.strike(w.pos).expect("a blow all round");
        assert_eq!(hit, r);
        assert!(!statues(&b).contains(&Some(to)), "that one broke");
        let left = statues(&b)
            .into_iter()
            .flatten()
            .any(|p| (p - from).length() < 42.0);
        assert!(left, "she left one where she was");
        assert!(statues(&b).iter().flatten().count() <= 3);
        while b.mode != Mode::Recover {
            tick(&mut w, &mut b, t);
        }
        assert!(b.vulnerable());
    }
}

#[test]
fn statues_survive_the_wire_wherever_they_stand() {
    // (Two whole numbers under 2^24 in a pair of floats.)
    for x in [-300.0f32, -154.0, -2.0, 0.0, 86.0, 298.0] {
        for y in [-160.0, 0.0, 64.0] {
            let mut w = World::new(&[(-700.0, 700.0, y)]);
            w.pos = V2::new(x, y);
            let t = V2::new(x + 40.0, y);
            let mut b = EnemyBrain::new(catalog().by_name("saltwidow").unwrap(), V2::ZERO, 20);
            b.take_hit_from(1, SIDE);
            for _ in 0..30 {
                tick(&mut w, &mut b, t);
            }
            let want = [V2::new(x - 88.0, y), V2::new(x + 88.0, y)];
            assert_eq!(statues(&b)[..2], want.map(Some));
        }
    }
}

#[test]
fn sluicejaw_goes_with_the_tide() {
    let mut w = hall(200.0);
    let t = V2::new(300.0, 0.0);
    w.water = Some(1.0);
    let mut b = awake("sluicejaw", &mut w, t);
    let far = |w: &mut World, b: &mut EnemyBrain| {
        // How far it walks in a second towards someone out of reach of its moves.
        b.mini.ready = [99.0; 3];
        b.mode = Mode::Chase;
        let x = w.pos.x;
        for _ in 0..60 {
            tick(w, b, V2::new(if x > 30.0 { -250.0 } else { 250.0 }, 0.0));
        }
        (w.pos.x - x).abs()
    };
    let high = far(&mut w, &mut b);
    assert!(!gates_open(&b) && !b.vulnerable());
    assert_eq!(b.worth(100, SIDE), 60);
    assert_ne!(b.sprite_anim(V2::ZERO), "bare");
    w.water = Some(0.0);
    let low = far(&mut w, &mut b);
    assert!(high > low * 3.0, "{high} {low}");
    assert_eq!(b.sprite_anim(V2::ZERO), "bare");
    let hp = b.hp;
    b.take_hit_from(100, SIDE);
    assert!((148..=151).contains(&(hp - b.hp)), "{}", hp - b.hp);
}

/// Whoever floats over it at high water is answered: it neither wards itself nor falls asleep, whole
/// again, because of the tide; and nobody shoots it from up there for nothing.
#[test]
fn sluicejaw_answers_a_swimmer_right_above_it() {
    for (dx, up) in [(0.0, 60.0), (0.0, 108.0), (20.0, 108.0), (-45.0, 90.0)] {
        let mut w = hall(200.0);
        w.water = Some(1.0);
        let mut b = awake("sluicejaw", &mut w, V2::new(60.0, 0.0));
        let mut shots = 0;
        for _ in 0..40 * 60 {
            let t = w.pos + V2::new(dx, -up);
            tick(&mut w, &mut b, t);
            assert!(engaged(&b) && !warded(&b), "{dx} {up}");
            shots += u32::from(b.mode == Mode::Attack && b.n == AttackId::Barrage);
        }
        assert!(shots > 60, "{dx} {up}: {shots}");
    }
}

#[test]
fn without_a_basin_sluicejaw_brings_its_own_tide() {
    let mut w = hall(200.0);
    let t = V2::new(120.0, 0.0);
    let mut b = awake("sluicejaw", &mut w, t);
    let (mut low, mut high) = (0, 0);
    for _ in 0..40 * 60 {
        tick(&mut w, &mut b, t);
        low += u32::from(tide(&b) == 0.0);
        high += u32::from(tide(&b) == 1.0);
    }
    assert!(low > 10 * 60 && high > 10 * 60, "{low} {high}");
}

#[test]
fn sluicejaw_rides_out_open_and_can_be_jumped() {
    let mut w = hall(200.0);
    let t = V2::new(150.0, 0.0);
    let mut b = awake("sluicejaw", &mut w, t);
    w.water = Some(1.0);
    until_own(&mut w, &mut b, t);
    assert!(matches!(danger(&b, w.pos)[..], [Danger::Line(..)]));
    let from = w.pos.x;
    while !live(&b) {
        tick(&mut w, &mut b, t);
    }
    let mut touched = false;
    while live(&b) {
        assert!(b.vulnerable(), "gates open");
        touched |= b.contact_rect(w.pos).intersects(&body(t));
        // At the top of a jump (three tiles) it passes underneath.
        assert!(
            !b.contact_rect(w.pos)
                .intersects(&body(V2::new(w.pos.x, -48.0)))
        );
        tick(&mut w, &mut b, t);
    }
    assert!(touched && (w.pos.x - from).abs() > 200.0);
}

#[test]
fn the_figurehead_hauls_herself_along_her_chain() {
    let mut w = hall(200.0);
    let t = V2::new(180.0, 0.0);
    let mut b = awake("figurehead", &mut w, t);
    until_own(&mut w, &mut b, t);
    let bite = b.aim;
    assert_eq!(bite, t);
    assert!(danger(&b, w.pos).contains(&Danger::Spot(bite)));
    let mut shots = Vec::new();
    let mut hauled = false;
    let mut last = 0.0;
    while b.mode != Mode::Recover {
        for e in tick(&mut w, &mut b, t) {
            if let BrainEvent::Fire { pos, vel, .. } = e {
                shots.push((pos, vel));
            }
        }
        if let Some(a) = anchor(&b, w.pos).filter(|_| b.r == 0) {
            assert!(a.x >= last - 0.1, "it flies out");
            last = a.x;
        }
        if let Some((r, ..)) = b.strike(w.pos) {
            assert_eq!(b.r, 2, "only while she hauls");
            hauled |= r.intersects(&body(V2::new(100.0, 0.0)));
            // Jump, and she goes by underneath.
            assert!(!r.intersects(&body(V2::new(w.pos.x, -40.0))));
        }
    }
    assert!(hauled, "through whoever stands between");
    assert!((w.pos.x - bite.x).abs() < 20.0, "{:?}", w.pos);
    // Thrown at the spot, then stuck there for everyone to strike.
    assert_eq!(shots.len(), 2);
    assert!(shots[0].1.x > 200.0 && shots[1].1 == V2::ZERO);
    assert!((shots[1].0 - bite).length() < 8.0);
    assert!(
        projectile_def(projectile_id("figurehead_anchor"))
            .unwrap()
            .strikable
    );
}

#[test]
fn an_anchor_struck_loose_trips_her() {
    let mut w = hall(200.0);
    let t = V2::new(180.0, 0.0);
    let mut b = awake("figurehead", &mut w, t);
    struck(&mut b, "figurehead_anchor");
    assert_ne!(b.mode, Mode::Stunned, "not while she holds it");
    until_own(&mut w, &mut b, t);
    let mut stuck = 0;
    while !(live(&b) && b.r == 1) {
        tick(&mut w, &mut b, t);
    }
    while b.r == 1 {
        tick(&mut w, &mut b, t);
        stuck += 1;
    }
    assert!(stuck >= 25, "time to strike it: {stuck} ticks");
    struck(&mut b, "figurehead_splinter");
    assert_ne!(b.mode, Mode::Stunned);
    struck(&mut b, "figurehead_anchor");
    assert_eq!(b.mode, Mode::Stunned);
    assert!(b.vulnerable() && b.strike(w.pos).is_none() && anchor(&b, w.pos).is_none());
}

#[test]
fn nought_lets_a_bubble_rise_towards_everyone() {
    let mut w = hall(200.0);
    let foes = [V2::new(120.0, 0.0), V2::new(-160.0, 0.0)];
    let mut b = awake("divernought", &mut w, foes[0]);
    until_own(&mut w, &mut b, foes[0]);
    let mut sides = [0, 0];
    while b.mode != Mode::Recover {
        for e in w.step(&mut b, &foes) {
            if let BrainEvent::Fire { kind, vel, .. } = e {
                let p = projectile_def(kind).unwrap();
                assert_eq!(p.key, "divernought_bubble");
                assert!(p.strikable, "a slash bursts it");
                // Slower than anyone walks, and it lives to get there.
                assert!(vel.length() < 90.0 && vel.length() * p.life > 260.0);
                sides[usize::from(vel.x < 0.0)] += 1;
            }
        }
    }
    assert!(sides[0] >= 1 && sides[1] >= 1, "{sides:?}");
}

#[test]
fn after_the_mortar_come_the_steps() {
    let mut w = hall(200.0);
    let t = V2::new(60.0, 0.0);
    let mut b = awake("stairwright", &mut w, t);
    for _ in 0..3 {
        until_own(&mut w, &mut b, t);
        assert!(matches!(danger(&b, w.pos)[..], [Danger::Box(_)]));
        while b.mode != Mode::Recover {
            tick(&mut w, &mut b, t);
        }
        let next = loop {
            tick(&mut w, &mut b, t);
            if b.mode == Mode::Windup {
                break b.n;
            }
        };
        assert_eq!(next, AttackId::Downpour);
    }
    // Even heavy, a jump clears a step.
    let p = crate::logic::movement::MoveParams::default();
    let jump = p.jump_velocity * p.jump_velocity / (2.0 * p.gravity * 1.5);
    let step = projectile_def(projectile_id("stairwright_step")).unwrap();
    assert!(jump > step.size[1] + 2.0, "{jump}");
}

#[test]
fn the_neighbour_stamps_overhead_and_comes_down_beside_you() {
    let mut w = hall(128.0);
    let t = V2::new(90.0, 0.0);
    let mut b = awake("upstairs", &mut w, t);
    until_own(&mut w, &mut b, t);
    let (mut marks, mut up, mut warned) = (0, 0, 0);
    let mut hit = false;
    while b.mode != Mode::Recover {
        for e in tick(&mut w, &mut b, t) {
            if let BrainEvent::Fire { kind, delay, .. } = e {
                assert_eq!(kind, projectile_id("upstairs_plaster"));
                assert!(delay >= 0.6);
                marks += 1;
            }
        }
        if overhead(&b) {
            up += 1;
            assert!(posture(&b).turned && b.contact_damage().is_none());
            assert!(b.strike(w.pos).is_none());
            assert!(w.pos.y < -60.0, "against the ceiling: {:?}", w.pos);
            // A jump and an up-slash reach it.
            let swing = Rect::new(w.pos.x - 15.0, -53.0 - 58.0, 30.0, 30.0);
            assert!(b.hurt_rect(w.pos).intersects(&swing));
            if b.r == 4 {
                warned += 1;
                assert_eq!(danger(&b, w.pos), [Danger::Spot(b.aim)]);
            }
        }
        if let Some((r, ..)) = b.strike(w.pos) {
            hit |= r.intersects(&body(t));
        }
        assert!(up < 6 * 60, "stuck up there");
    }
    assert_eq!(marks, 6, "three stamps, two spots each");
    assert!(up > 150 && warned >= 40 && hit, "{up} {warned} {hit}");
    assert!(w.on_floor && (w.pos.x - t.x).abs() < 40.0, "{:?}", w.pos);
}

#[test]
fn one_blow_knocks_the_neighbour_down() {
    let mut w = hall(144.0);
    let t = V2::new(40.0, 0.0);
    let mut b = awake("upstairs", &mut w, t);
    until_own(&mut w, &mut b, t);
    while !(overhead(&b) && b.r == 2) {
        tick(&mut w, &mut b, t);
    }
    // (The tick of a burn comes from nowhere.)
    b.take_hit(1);
    assert!(overhead(&b) && b.mode == Mode::Attack);
    b.take_hit_from(1, V2::new(0.0, -60.0));
    assert_eq!(b.mode, Mode::Stunned);
    for _ in 0..60 {
        tick(&mut w, &mut b, t);
    }
    assert!(w.on_floor && b.vulnerable() && !posture(&b).turned);
}

#[test]
fn without_a_ceiling_the_neighbour_stays_on_the_floor() {
    for high in [80.0, 200.0] {
        let mut w = hall(high);
        let t = V2::new(60.0, 0.0);
        let mut b = awake("upstairs", &mut w, t);
        let mut others = 0;
        for _ in 0..30 * 60 {
            let ev = tick(&mut w, &mut b, t);
            assert_ne!(b.n, AttackId::Own);
            others += ev
                .iter()
                .filter(|e| matches!(e, BrainEvent::Telegraph { .. }))
                .count();
        }
        assert!(others > 6, "{others}");
    }
}

#[test]
fn blows_from_one_side_tip_the_linewalker_over() {
    let mut w = hall(200.0);
    let t = V2::new(60.0, 0.0);
    let mut b = awake("linewalker", &mut w, t);
    b.max_hp = 100_000;
    b.hp = b.max_hp;
    let (right, left) = (V2::new(40.0, -10.0), V2::new(-40.0, -10.0));
    // By turns from both sides, or from below: it keeps its balance.
    for _ in 0..12 {
        b.take_hit_from(1, right);
        b.take_hit_from(1, left);
        b.take_hit_from(1, V2::new(5.0, -60.0));
    }
    assert_eq!(lean(&b), 0);
    for i in 1..5i8 {
        b.take_hit_from(1, left);
        tick(&mut w, &mut b, t);
        assert_eq!(lean(&b), -i);
        assert_ne!(b.mode, Mode::Stunned);
    }
    b.mode = Mode::Chase;
    assert_eq!(b.sprite_anim(V2::ZERO), "lean");
    assert_eq!(posture(&b).side, -1);
    assert!(posture(&b).tilt < 0.0, "it shows how far");
    b.take_hit_from(1, left);
    assert_eq!(b.mode, Mode::Stunned);
    let mut down = 0;
    while b.mode == Mode::Stunned {
        assert!(b.vulnerable());
        tick(&mut w, &mut b, t);
        down += 1;
    }
    assert!((205..=215).contains(&down), "{down}");
    assert_eq!(lean(&b), 0, "up again");
}

#[test]
fn the_linewalkers_whirl_is_low_enough_to_jump() {
    let mut w = hall(200.0);
    let t = V2::new(120.0, 0.0);
    let mut b = awake("linewalker", &mut w, t);
    until_own(&mut w, &mut b, t);
    let mut hit = false;
    while b.mode != Mode::Recover {
        tick(&mut w, &mut b, t);
        if let Some((r, ..)) = b.strike(w.pos).filter(|_| live(&b)) {
            hit |= r.intersects(&body(t));
            assert!(!r.intersects(&body(V2::new(w.pos.x, -40.0))));
        }
    }
    assert!(hit);
}

#[test]
fn deadweight_swings_three_times_and_hangs_open_at_the_ends() {
    for high in [120.0, 260.0] {
        let mut w = hall(high);
        w.pos = V2::new(0.0, -20.0);
        w.on_floor = false;
        let t = V2::new(40.0, 0.0);
        let mut b = awake("deadweight", &mut w, t);
        until_own(&mut w, &mut b, t);
        let wide = f32::from(b.meter);
        assert!(wide >= 48.0);
        assert_eq!(danger(&b, w.pos).len(), 4, "the way it will go");
        let mid = b.aim.x;
        while !live(&b) || b.r == 0 {
            tick(&mut w, &mut b, t);
        }
        let (mut passes, mut open, mut fastest, mut side) = (0, 0, 0.0f32, w.pos.x < mid);
        let mut hit = false;
        while b.mode != Mode::Recover {
            tick(&mut w, &mut b, t);
            if (w.pos.x < mid) != side {
                side = !side;
                passes += 1;
            }
            if live(&b) && b.vulnerable() {
                open += 1;
                assert!(b.strike(w.pos).is_none(), "still: it hurts nobody");
            }
            if let Some((r, ..)) = b.strike(w.pos) {
                hit |= r.intersects(&body(V2::new(mid, 0.0)));
                if (w.pos.x - mid).abs() < 20.0 {
                    fastest = fastest.max(w.vel.x.abs());
                    assert!(!r.intersects(&body(V2::new(mid, -40.0))), "to be jumped");
                }
            }
            assert!((w.pos.x - mid).abs() <= wide + 6.0);
        }
        assert_eq!(passes, 3);
        assert!(hit && fastest > 150.0, "{hit} {fastest}");
        assert!(open > 45, "open at the ends: {open} ticks");
    }
}

#[test]
fn deadweight_has_no_room_to_swing_in_a_shaft() {
    let mut w = World::new(&[(-60.0, 60.0, 0.0)]);
    w.solids.push(Rect::new(-60.0, -260.0, 120.0, 64.0));
    w.pos = V2::new(0.0, -40.0);
    let t = V2::new(20.0, 0.0);
    let mut b = awake("deadweight", &mut w, t);
    for _ in 0..30 * 60 {
        tick(&mut w, &mut b, t);
        assert_ne!(b.n, AttackId::Own);
    }
}

#[test]
fn deadweight_swings_no_wider_than_a_step_in_the_floor_lets_it() {
    // A step to the left: the swing is narrowed; one too close: it doesn't swing at all.
    for (x, wide) in [(-90.0, Some(0..120)), (-56.0, None)] {
        let mut w = hall(200.0);
        w.solids.push(Rect::new(x, -16.0, 16.0, 16.0));
        w.pos = V2::new(0.0, -60.0);
        w.on_floor = false;
        let t = V2::ZERO;
        let mut b = awake("deadweight", &mut w, t);
        let Some(wide) = wide else {
            for _ in 0..60 * 40 {
                tick(&mut w, &mut b, t);
                assert_ne!(b.n, AttackId::Own);
            }
            continue;
        };
        until_own(&mut w, &mut b, t);
        assert!(wide.contains(&i32::from(b.meter)), "{}", b.meter);
        while b.mode != Mode::Recover {
            tick(&mut w, &mut b, t);
            assert!(!(live(&b) && b.r > 0) || w.wall == 0, "against the step");
        }
    }
}
