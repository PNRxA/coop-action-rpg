//! What a player sees of a blow before it starts: every kind is put at every distance from somebody
//! who stands still, shot from there and left alone, and where it is when it begins its wind-up (or
//! when a shot of its comes to be) is held against the picture that player is sure to have.

use super::tests_range::*;
use super::*;
use crate::tuning::CameraTuning;
use crate::view::VIEW;
use std::collections::BTreeMap;

/// The part of a zone somebody standing at `feet` has on screen whichever way they look and wherever
/// the camera's dead zone left it. (At the edge of a zone the picture shows more on the other side.)
fn sure_view(feet: V2, cam: &CameraTuning) -> Rect {
    let c = V2::new(feet.x, feet.y + cam.offset_y);
    let half = V2::new(VIEW.x / 2.0 - cam.look_ahead, VIEW.y / 2.0);
    let (up, down) = (half.y - cam.dead_zone_up, half.y - cam.dead_zone_down);
    Rect::new(c.x - half.x, c.y - up, 2.0 * half.x, up + down)
}

/// Farthest starts out of view of one kind: px to the side, px up or down.
type Out = BTreeMap<&'static str, (i32, i32)>;

fn watch(b: &mut EnemyBrain, w: &mut World, you: V2, secs: f32, shot: bool, out: &mut Out) {
    let (view, key) = (sure_view(you, &CameraTuning::default()), b.def.key.as_str());
    b.max_hp = 1_000_000;
    b.hp = b.max_hp;
    for i in 0..(secs / DT) as u32 {
        if shot && i % 48 == 0 {
            shoot(b, w, you, 1);
        }
        let ev = w.step(b, &[you]);
        for e in ev {
            let from = match e {
                BrainEvent::Telegraph { .. } => b.hurt_rect(w.pos),
                BrainEvent::Fire { pos, .. } => Rect::new(pos.x - 2.0, pos.y - 2.0, 4.0, 4.0),
                _ => continue,
            };
            if !from.intersects(&view) {
                let d = from.center() - you;
                let far = out.entry(key).or_default();
                far.0 = far.0.max(d.x.abs() as i32);
                far.1 = far.1.max(d.y.abs() as i32);
            }
        }
    }
}

fn measure() -> (Out, Out) {
    let (mut calm, mut shot_at) = (Out::new(), Out::new());
    for def in catalog()
        .kinds
        .iter()
        .filter(|k| !k.is_part() && !k.is_boss())
    {
        for dx in (60..=540).step_by(60) {
            for up in [0.0, 100.0, 160.0, 220.0] {
                for shot in [false, true] {
                    let you = V2::new(dx as f32, -up);
                    let (mut b, mut w) = (EnemyBrain::new(def, V2::ZERO, 1), World::new());
                    if up > 0.0 {
                        w.ledges.push((you.x - 40.0, you.x + 40.0, up));
                    }
                    let out = if shot { &mut shot_at } else { &mut calm };
                    watch(&mut b, &mut w, you, 5.0, shot, out);
                }
            }
        }
    }
    for (key, walls, spots) in ARENAS {
        for you in spots
            .into_iter()
            .chain([V2::new(walls.0 + 20.0, 0.0), V2::new(walls.1 - 20.0, 0.0)])
        {
            for phase in 1..=3 {
                let (mut b, mut w) = (brain(key), World::new());
                w.walls = walls;
                if you.y < 0.0 {
                    w.ledges.push((you.x - 40.0, you.x + 40.0, -you.y));
                }
                b.phase = phase;
                watch(&mut b, &mut w, you, 40.0, false, &mut calm);
            }
        }
    }
    (calm, shot_at)
}

#[test]
fn who_strikes_from_out_of_view() {
    let (calm, shot_at) = measure();
    println!("by themselves: {calm:?}\nshot from afar: {shot_at:?}");
    // Left alone, hardly anybody does: bosses across their arenas, who hangs high over one, and who was
    // called or keeps running. Shot from afar, everyone with a ranged answer, as it should be: whoever
    // waited until they were in view would be shot for free. So nobody is held back; the one they aim at
    // has a sign at the edge of the picture (`logic/sound_signs.rs`, `meant_for_me`), from however far.
    // A new kind in this list wants a second look: may it?
    let known = [
        "caretaker",
        "colossus",
        "counterpoise",
        "falselight",
        "glintwing",
        "hushmote",
        "kilnwraith",
        "loftling",
        "ratchethen",
        "shoalmother",
        "soughmother",
        "tuningtoad",
    ];
    assert_eq!(calm.keys().copied().collect::<Vec<_>>(), known);
    assert!(shot_at.len() > 20, "{shot_at:?}");
}
