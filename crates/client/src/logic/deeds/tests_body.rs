//! Can the deeds of the body be done as their texts say? Played with the real movement controller in
//! the real levels, against the tile collider that proves the levels passable (`logic/reach.rs`),
//! from places that a new character can stand at.

use std::collections::{BTreeSet, VecDeque};
use std::path::Path;

use super::body::{self, Body, Now};
use super::deed;
use super::notes::Note;
use crate::logic::math::{Rect, V2};
use crate::logic::movement::{AttackDir, Contacts, Controller, MoveInput, MoveParams};
use crate::logic::reach::{Collider, Pattern, explore, patterns};
use crate::logic::tide::{self, Tide};
use crate::logic::weight::{self, Hollow};
use crate::logic::wind::{self, Current, CurrentKind};
use crate::logic::zone::{Biome, ObjKind, TILE, ZoneDef};

const DT: f32 = 1.0 / 60.0;

fn zone(id: &str) -> ZoneDef {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
    ZoneDef::parse(&std::fs::read_to_string(dir.join(format!("{id}.zone"))).unwrap()).unwrap()
}

/// With wall and double jump, as strong as the game makes them (`nodes/game/kit.rs`).
fn skilled() -> MoveParams {
    let mv = &crate::logic::kit::kit().movement;
    MoveParams {
        air_jumps: 1,
        air_jump_mul: mv.double_jump_pct / 100.0,
        wall_jump: true,
        wall_jump_push: mv.wall_jump_push,
        ..MoveParams::default()
    }
}

/// Everywhere a new character can stand in `z` (feet).
fn stands(z: &ZoneDef) -> Vec<V2> {
    let mut from: Vec<V2> = z.exits.iter().map(|e| e.arrival).collect();
    from.push(z.spawn);
    let c = Collider::new(z);
    let spots = explore(z, &from, MoveParams::default()).spots;
    let feet = |(x, y): &(i32, i32)| V2::new((*x as f32 + 0.5) * TILE, (y + 1) as f32 * TILE);
    let on = |f: &V2| c.on_floor(f.x, f.y) && !c.hits_solid(Collider::body(f.x, f.y));
    spots.iter().map(feet).filter(on).collect()
}

/// One body in a level: what `nodes/player.rs` does with the controller, and the deeds' watcher.
struct Sim<'a> {
    z: &'a ZoneDef,
    c: &'a Collider,
    tides: Vec<Tide>,
    air: Vec<Current>,
    hollows: Vec<Hollow>,
    ctl: Controller,
    feet: V2,
    vel: V2,
    clock: f64,
    /// The clock stands still (still water).
    still: bool,
    t: f32,
    on: Contacts,
    body: Body,
    said: Vec<Note>,
    /// Foes that stand there, and what each slash has met.
    foes: Vec<Rect>,
    met: BTreeSet<(u32, usize)>,
}

impl<'a> Sim<'a> {
    fn new(z: &'a ZoneDef, c: &'a Collider, p: MoveParams, feet: V2, clock: f64) -> Self {
        let mut s = Self {
            z,
            c,
            tides: tide::tides(z),
            air: wind::currents(z),
            hollows: weight::hollows(z),
            ctl: Controller::new(p),
            feet,
            vel: V2::ZERO,
            clock,
            still: false,
            t: 0.0,
            on: Contacts::default(),
            body: Body::default(),
            said: Vec::new(),
            foes: Vec::new(),
            met: BTreeSet::new(),
        };
        s.on = s.contacts();
        s
    }

    fn contacts(&self) -> Contacts {
        Contacts {
            on_floor: self.vel.y >= 0.0 && self.c.on_floor(self.feet.x, self.feet.y),
            wall: self.c.wall(self.feet.x, self.feet.y),
        }
    }

    fn tick(&mut self, input: MoveInput) {
        self.ctl.water = tide::water_at(&self.tides, self.feet, self.clock, 0.0);
        self.ctl.air = wind::air_at(&self.air, self.feet, self.clock);
        self.ctl.set_weight(
            weight::weight_at(&self.hollows, self.feet, self.clock, None),
            0,
        );
        let (mut v, ev) = self.ctl.step(DT, &input, self.on, self.vel);
        let mut bounced = None;
        if let Some((blade, dir)) = self.ctl.attack_hitbox(self.feet) {
            let swing = self.ctl.swing_id();
            let hits = (0..self.foes.len())
                .filter(|i| blade.intersects(&self.foes[*i]) && self.met.insert((swing, *i)))
                .count();
            if hits > 0 {
                self.ctl.on_hit_landed(dir, &mut v);
                bounced = (dir == AttackDir::Down).then_some(swing);
            }
        }
        let (x, y, v) = self.c.slide(self.feet.x, self.feet.y, v * DT, v);
        self.feet = V2::new(x, y);
        self.vel = v;
        self.on = self.contacts();
        let here = (self.z.id.as_str(), self.z.biome);
        self.said.extend(self.body.tick(&Now {
            bounced,
            ..Now::of(
                here, DT, &self.ctl, &input, &ev, self.on, self.feet, self.vel,
            )
        }));
        self.t += DT;
        if !self.still {
            self.clock += f64::from(DT);
        }
    }

    /// Plays `secs` with the keys `f` presses.
    fn play(&mut self, secs: f32, mut f: impl FnMut(&Self) -> MoveInput) {
        let end = self.t + secs;
        while self.t < end {
            let input = f(self);
            self.tick(input);
        }
    }

    fn times(&self, id: &str) -> usize {
        self.said.iter().filter(|n| n.id() == id).count()
    }

    fn best(&self, id: &str) -> u32 {
        let of = self.said.iter().filter_map(|n| match n {
            Note::Best(what, n) if *what == id => Some(*n),
            _ => None,
        });
        of.max().unwrap_or(0)
    }
}

fn steer(x: f32) -> MoveInput {
    MoveInput {
        x,
        ..Default::default()
    }
}

fn need(id: &str) -> u32 {
    deed(id).unwrap().most()
}

/// Whoever floats in a basin at low water and lets go of everything has the deed at high water, in
/// every basin that rises far enough.
#[test]
fn a_rising_tide_carries_up_whoever_lets_it() {
    let mut rides = 0;
    for id in ["tidelocks", "bell_deeps"] {
        let z = zone(id);
        let c = Collider::new(&z);
        for t in tide::tides(&z) {
            if t.is_still() || t.high - t.low < (body::RISE + 1.0) * TILE {
                continue;
            }
            let start = -t.phase;
            let afloat = t.surface_y(start, 0.0) + tide::FLOAT_DEPTH.min(t.low);
            let mut done = 0;
            let mut free = 0;
            for i in 1..(t.w / TILE) as i32 {
                let feet = V2::new(t.x + i as f32 * TILE, afloat);
                let up = (0..=(body::RISE + 1.0) as i32)
                    .all(|k| !c.hits_solid(Collider::body(feet.x, feet.y - k as f32 * TILE)));
                if !up {
                    continue;
                }
                free += 1;
                let mut s = Sim::new(&z, &c, MoveParams::default(), feet, start);
                s.play(t.period as f32 - 0.5, |_| steer(0.0));
                assert!(s.times("rising_tide") <= 1, "{id}: one tide is one ride");
                done += s.times("rising_tide");
            }
            println!(
                "{id}: {:.0} tiles in {:.0} s: {done} of {free} places",
                (t.high - t.low) / TILE,
                t.period
            );
            assert!(free > 0 && done == free, "{id}: {done} of {free}");
            rides += 1;
        }
    }
    assert!(rides >= 2, "{rides} basins");
}

/// High water that stands still: diving, floating up and kicking about bring nothing.
#[test]
fn a_swimmer_in_still_water_rises_nowhere() {
    let z = zone("bell_deeps");
    let c = Collider::new(&z);
    let t = tide::tides(&z)
        .into_iter()
        .max_by(|a, b| a.high.total_cmp(&b.high))
        .unwrap();
    let high = t.period * 0.6 - t.phase;
    assert_eq!(t.stage(high), tide::Stage::High);
    let clear = |i: &i32| {
        let x = t.x + *i as f32 * TILE;
        (0..10).all(|k| {
            let y = t.surface_y(high, 0.0) + tide::FLOAT_DEPTH + k as f32 * TILE;
            !c.hits_solid(Collider::body(x, y))
        })
    };
    let i = (1..(t.w / TILE) as i32).find(clear).unwrap();
    let feet = V2::new(
        t.x + i as f32 * TILE,
        t.surface_y(high, 0.0) + tide::FLOAT_DEPTH,
    );
    type Swim = fn(f32) -> MoveInput;
    let swims: [(&str, Swim); 4] = [
        ("floats", |_| steer(0.0)),
        ("dives", |t| MoveInput {
            down: t % 3.0 < 1.5,
            ..steer(0.0)
        }),
        ("bobs", |t| MoveInput {
            down: t % 0.6 < 0.3,
            ..steer(0.0)
        }),
        ("dives and kicks up", |t| MoveInput {
            down: t % 3.0 < 1.5,
            jump_pressed: t % 3.0 >= 1.5 && t % 0.4 < DT,
            ..steer(0.0)
        }),
    ];
    for (how, keys) in swims {
        let mut s = Sim::new(&z, &c, MoveParams::default(), feet, high);
        s.still = true;
        let mut deepest = 0.0f32;
        s.play(120.0, |s| {
            deepest = deepest.max(s.feet.y - feet.y);
            keys(s.t)
        });
        println!("{how}: {:.0} px deep", deepest);
        assert_eq!(s.times("rising_tide"), 0, "{how}");
        assert!(!how.starts_with("dives") || deepest > 100.0, "{how}");
    }
}

/// From the way in to the top ledge with a new character's moves (nobody hurts it here): hops from
/// ledge to ledge are looked for one by one, then played in one go.
#[test]
fn the_chimney_can_be_climbed() {
    let z = zone(body::CHIMNEY);
    let c = Collider::new(&z);
    let p = MoveParams::default();
    // (No run-ups: every hop begins standing.)
    let hops: Vec<Pattern> = patterns(p).into_iter().filter(|h| !h.running).collect();
    let hop = |s: &mut Sim, h: &Pattern| {
        let t0 = s.t;
        s.play(1.6, |s| {
            let t = s.t - t0;
            if t > 0.1 && s.on.on_floor {
                return steer(0.0);
            }
            h.input(t, DT)
        });
        s.on.on_floor
    };
    let start = |feet| {
        let mut s = Sim::new(&z, &c, p, feet, 0.0);
        s.play(0.6, |_| steer(0.0));
        s
    };
    let spot = |f: V2| c.spot(f.x, f.y);
    let mut seen = BTreeSet::from([spot(z.spawn)]);
    let mut queue = VecDeque::from([(z.spawn, Vec::new())]);
    let mut up = None;
    while let Some((feet, way)) = queue.pop_front() {
        if feet.y < 5.0 * TILE {
            up = Some(way);
            break;
        }
        for (i, h) in hops.iter().enumerate() {
            let mut s = start(feet);
            if hop(&mut s, h) && seen.insert(spot(s.feet)) {
                let mut way = way.clone();
                way.push(i);
                queue.push_back((s.feet, way));
            }
        }
    }
    let way = up.expect("a way up");
    let mut s = start(z.spawn);
    for i in &way {
        hop(&mut s, &hops[*i]);
    }
    println!(
        "chimney: {} hops, {:.0} s, {:.1} tiles from the top",
        way.len(),
        s.t,
        s.feet.y / TILE
    );
    assert_eq!(s.times("chimney"), 1);
}

/// In every gust lane where one can stand: a dash against it counts, one with it doesn't.
#[test]
fn every_gust_can_be_dashed_into() {
    let mut lanes = 0;
    for id in [
        "gale_stair",
        "banner_bridges",
        "windbreak_gallery",
        "chime_spires",
        "breathing_hall",
    ] {
        let z = zone(id);
        assert_eq!(z.biome, Biome::Gale);
        let c = Collider::new(&z);
        let at = stands(&z);
        for g in wind::currents(&z) {
            let CurrentKind::Gust { dir, .. } = g.kind else {
                continue;
            };
            let blows = (0..600)
                .map(|i| f64::from(i) * 0.1)
                .find(|t| g.stage(*t) == wind::Stage::Blowing);
            let blows = blows.unwrap() + 0.1;
            let inside = |f: &&V2| g.air_at(**f, blows).push != 0.0;
            let Some(feet) = at.iter().find(inside) else {
                println!("{id}: nobody stands in the gust at {:?}", g.area.pos);
                continue;
            };
            lanes += 1;
            for (way, n) in [(-dir, 1), (dir, 0)] {
                let mut s = Sim::new(&z, &c, MoveParams::default(), *feet, blows);
                s.play(0.5, |s| MoveInput {
                    dash_pressed: s.t < DT * 0.5,
                    ..steer(way)
                });
                assert_eq!(s.times("against_wind"), n, "{id} {feet:?} {way}");
            }
        }
    }
    println!("{lanes} gust lanes");
    assert!(lanes >= 2);
}

/// Walks off every ledge of `z` (both ways, steering on, letting go or turning back) and says where `id` came.
fn falls(z: &ZoneDef, id: &str, clocks: &[f64]) -> Vec<V2> {
    let c = Collider::new(z);
    let mut out = Vec::new();
    for feet in stands(z) {
        let edge = |d: f32| !c.on_floor(feet.x + d * TILE, feet.y);
        let mut any = false;
        for d in [-1.0f32, 1.0] {
            if !edge(d) {
                continue;
            }
            for (hold, then) in [(0.2, 0.0), (0.4, 0.0), (6.0, 0.0), (0.4, -d), (0.7, -d)] {
                for clock in clocks {
                    let mut s = Sim::new(z, &c, MoveParams::default(), feet, *clock);
                    s.play(6.0, |s| {
                        // (Off the ledge, and back over what lies beneath for a moment.)
                        let back = s.t < hold + 0.4;
                        steer(match s.t < hold {
                            true => d,
                            false if back => then,
                            false => 0.0,
                        })
                    });
                    any |= s.times(id) > 0;
                }
            }
        }
        if any {
            out.push(feet);
        }
    }
    out
}

/// There are places to fall twelve tiles into deep water by just walking off a ledge. (No updraft
/// of the Galewell has twelve tiles of open air to fall through: they catch nobody for this.)
#[test]
fn a_soft_landing_is_a_step_away() {
    let clocks = [0.0, 3.0, 6.0, 9.0, 12.0, 15.0, 18.0];
    for id in ["tidelocks", "bell_deeps"] {
        let from = falls(&zone(id), "soft_landing", &clocks);
        println!("{id}: {} places, {:?}", from.len(), from.first());
        assert!(from.len() >= 5, "{id}");
    }
}

#[test]
fn there_are_drops_of_twenty_five_tiles() {
    let mut zones = 0;
    for id in [
        "bellows_shaft",
        "prism_chimney",
        "long_plumb",
        "chime_spires",
    ] {
        let from = falls(&zone(id), "quicker_down", &[0.0]);
        println!("{id}: {} places, {:?}", from.len(), from.first());
        zones += usize::from(!from.is_empty());
    }
    assert!(zones >= 2, "{zones} zones");
}

/// One plain jump off a ledge of the Plumbless is long enough: nobody needs a second jump or wings.
#[test]
fn hang_time_is_one_plain_jump() {
    let mut most = 0.0f32;
    let mut zones = 0;
    for id in ["long_plumb", "loose_stair", "slack_lines", "upside_row"] {
        let z = zone(id);
        assert_eq!(z.biome, Biome::Dusk);
        let c = Collider::new(&z);
        let mut places = 0;
        for feet in stands(&z) {
            let done = [-1.0f32, 0.0, 1.0].into_iter().any(|d| {
                let mut s = Sim::new(&z, &c, MoveParams::default(), feet, 0.0);
                s.play(7.0, |s| MoveInput {
                    jump_pressed: s.t < DT * 0.5,
                    jump_held: true,
                    ..steer(if s.t < 0.5 { d } else { 0.0 })
                });
                most = most.max(s.best("hang_time") as f32);
                s.best("hang_time") >= need("hang_time")
            });
            places += usize::from(done);
        }
        println!("{id}: {places} places");
        zones += usize::from(places > 0);
    }
    println!("longest: {most} s");
    assert!(zones >= 1);
}

/// Every crumbling ledge of the Cinderworks that can be stood on: a jump in its last moment counts,
/// also one just after it went; one at once doesn't.
#[test]
fn a_crumbling_ledge_can_be_left_in_its_last_moment() {
    let mut ledges = 0;
    for id in ["slag_galleries", "cinder_gate"] {
        let z = zone(id);
        assert_eq!(z.biome, Biome::Foundry);
        let whole = Collider::new(&z);
        let mut bare = z.clone();
        bare.objects.retain(|o| o.kind != ObjKind::Crumble);
        let gone = Collider::new(&bare);
        let at = stands(&z);
        for o in z.objects.iter().filter(|o| o.kind == ObjKind::Crumble) {
            let top = V2::new((o.cell.0 as f32 + 0.5) * TILE, o.cell.1 as f32 * TILE);
            if !at.iter().any(|f| (*f - top).length() < 2.0) {
                continue;
            }
            ledges += 1;
            // (It shakes for 0.5 s: `CRUMBLE_SHAKE` of `nodes/props.rs`.)
            for (jump, n) in [(0.1, 0), (0.45, 1), (0.55, 1)] {
                let mut s = Sim::new(&z, &whole, MoveParams::default(), top, 0.0);
                s.tick(steer(0.0));
                s.body.shook(s.feet);
                let from = s.t;
                while s.t - from < 1.0 {
                    let t = s.t - from;
                    if t >= 0.5 {
                        s.c = &gone;
                    }
                    s.tick(MoveInput {
                        jump_pressed: t >= jump && t < jump + DT,
                        jump_held: true,
                        ..steer(0.0)
                    });
                }
                assert_eq!(s.times("last_one_off"), n, "{id} {:?} at {jump}", o.cell);
            }
        }
    }
    println!("{ledges} ledges");
    assert!(ledges >= 10);
}

/// From wall to wall: into one, off it as soon as one falls, across to the next.
fn wall_to_wall(s: &Sim, dir: &mut f32) -> MoveInput {
    let kick = !s.on.on_floor && f32::from(s.on.wall) == *dir && s.vel.y > -60.0;
    if kick {
        *dir = -*dir;
    }
    MoveInput {
        jump_pressed: kick || s.t < DT * 0.5,
        jump_held: true,
        ..steer(if kick { -*dir } else { *dir })
    }
}

#[test]
fn six_walls_and_the_whole_repertoire_have_their_places() {
    let (mut walls, mut tricks) = (0, 0);
    for id in ["prism_chimney", "bellows_shaft", "gale_stair", "rootwound"] {
        let z = zone(id);
        let c = Collider::new(&z);
        let (mut six, mut all) = (0, 0);
        for feet in stands(&z) {
            for d in [-1.0f32, 1.0] {
                let mut s = Sim::new(&z, &c, skilled(), feet, 0.0);
                let mut dir = d;
                s.play(8.0, |s| wall_to_wall(s, &mut dir));
                six += usize::from(s.best("no_floor") >= need("no_floor"));
                let mut s = Sim::new(&z, &c, skilled(), feet, 0.0);
                let (mut dir, mut off) = (d, None);
                s.play(3.0, |s| {
                    if s.best("no_floor") > 0 && off.is_none() {
                        off = Some(s.t);
                    }
                    let Some(t0) = off else {
                        return wall_to_wall(s, &mut dir);
                    };
                    let t = s.t - t0;
                    let at = |when: f32| t >= when && t < when + DT;
                    MoveInput {
                        jump_pressed: at(0.2),
                        jump_held: true,
                        dash_pressed: at(0.45),
                        ..steer(dir)
                    }
                });
                all += s.times("repertoire").min(1);
            }
        }
        println!("{id}: six walls from {six} places, the repertoire from {all}");
        walls += usize::from(six > 0);
        tricks += usize::from(all > 0);
    }
    assert!(walls >= 1 && tricks >= 2, "{walls} {tricks}");
}

/// Ten down-slashes on one foe's head, without touching the floor or the foe: small and big ones.
#[test]
fn a_foes_head_can_be_bounced_on_ten_times() {
    let z = zone("hub");
    let c = Collider::new(&z);
    // (Under the open sky.)
    let open = |f: &V2| (1..12).all(|k| !c.on_floor(f.x, f.y - k as f32 * TILE));
    let floor = stands(&z).into_iter().find(open).unwrap();
    for kind in ["shellgrub", "stonehorn", "anvilback", "colossus"] {
        let k = crate::logic::enemy_ai::catalog().by_name(kind).unwrap();
        let size = k.size_v();
        let foe = Rect::from_feet(floor, size.x, size.y);
        let over = V2::new(floor.x, foe.pos.y - 30.0);
        let mut s = Sim::new(&z, &c, MoveParams::default(), over, 0.0);
        s.foes = vec![foe];
        let mut touched = 0;
        s.play(12.0, |s| {
            let me = Rect::from_feet(s.feet, 10.0, 26.0);
            touched += u32::from(me.intersects(&foe));
            MoveInput {
                down: true,
                attack_pressed: s.vel.y > 0.0 && s.ctl.attack_ready() && {
                    s.feet.y > foe.pos.y - 26.0
                },
                ..steer(0.0)
            }
        });
        println!("{kind} {size:?}: {} bounces", s.best("bounce"));
        assert!(s.best("bounce") >= need("bounce"), "{kind}");
        assert_eq!(touched, 0, "{kind}: it hurts to land on it");
    }
    // Two foes at different heights under one slash are one bounce.
    let foe = Rect::from_feet(floor, 20.0, 20.0);
    let over = V2::new(floor.x, foe.pos.y - 26.0);
    let mut s = Sim::new(&z, &c, MoveParams::default(), over, 0.0);
    s.foes = vec![foe, Rect::new(foe.pos.x, foe.pos.y - 4.0, 20.0, 4.0)];
    s.play(0.3, |s| MoveInput {
        down: true,
        attack_pressed: s.t < DT * 0.5,
        ..steer(0.0)
    });
    assert_eq!(s.best("bounce"), 0);
}

/// Running counts by the tile; the wind alone wears nobody's soles.
#[test]
fn soles_wear_by_running_and_not_by_the_wind() {
    let z = zone("hub");
    let c = Collider::new(&z);
    let mut s = Sim::new(&z, &c, MoveParams::default(), z.spawn, 0.0);
    let x0 = s.feet.x;
    let mut far = 0.0f32;
    let mut last = x0;
    s.play(60.0, |s| {
        far += (s.feet.x - last).abs();
        last = s.feet.x;
        steer(if s.t % 2.0 < 1.0 { 1.0 } else { -1.0 })
    });
    let lots = (far / TILE) as usize / body::LOT as usize;
    assert!(
        lots >= 5 && s.times("worn_soles").abs_diff(lots) <= 1,
        "{lots}"
    );
    let z = zone("windbreak_gallery");
    let c = Collider::new(&z);
    let mut blown = 0.0f32;
    for feet in stands(&z) {
        let mut s = Sim::new(&z, &c, MoveParams::default(), feet, 0.0);
        s.play(8.0, |_| steer(0.0));
        blown = blown.max((s.feet.x - feet.x).abs() / TILE);
        assert_eq!(s.times("worn_soles"), 0);
    }
    assert!(blown > 1.0, "the wind moved nobody");
}

/// What the body does in a friendly duel is nobody's deed, and the climb it broke off goes on after it.
#[test]
fn a_duel_neither_counts_nor_breaks_a_run() {
    let z = zone(body::CHIMNEY);
    let c = Collider::new(&z);
    let low = |f: &V2| f.y / TILE >= 76.0;
    let at = stands(&z).into_iter().find(low).unwrap();
    let mut s = Sim::new(&z, &c, skilled(), at, 0.0);
    s.play(0.5, |_| steer(0.0));
    let was = s.body.lasting();
    assert!(was.1, "not on the way up");
    // (A long way in one tick would else be a journey, which ends a climb.)
    for i in 0..600 {
        s.body.pause(at + V2::new((i % 2) as f32 * 90.0, 0.0));
    }
    s.body.pause(at);
    let said = s.said.len();
    s.play(0.2, |_| steer(0.0));
    assert_eq!((s.body.lasting(), s.said.len()), (was, said));
}
