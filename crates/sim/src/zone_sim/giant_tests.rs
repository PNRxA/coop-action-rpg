use super::super::scene::*;
use super::super::{Clock, Hooks, Out, Setup};
use super::*;
use crate::content::Content;
use crate::giant::{Does, ZONE, pose};
use crate::zone_sim::Kept;
use coop_protocol::{Hit, Visitor};

/// Not a time by the clock.
const OFF: u64 = 1_000_000 * 7200 + 3600;

fn landing(n: u32) -> ZoneSim {
    let mut z = fresh(ZONE, 0, OFF, None);
    for id in 1..=n {
        enters(&mut z, id, Visitor::default());
        out(&mut z, id, 0.0);
    }
    z
}

fn fight(z: &ZoneSim) -> &Fight {
    &z.giant.as_ref().expect("the giant").fight
}

fn ground(z: &ZoneSim) -> Ground {
    fight(z).g
}

/// Player `id` stands on the landing, so far from its middle.
fn out(z: &mut ZoneSim, id: u32, dx: f32) {
    let at = ground(z).lamp() + V2::new(dx, 0.0);
    stands(z, id, at);
}

fn act(z: &mut ZoneSim, id: u32, act: Act, arg: u32) {
    let pos = [0.0; 2];
    let act = act.num();
    z.hears(PlayerId(id), &GameEvent::GiantAct { act, arg, pos });
}

/// Called, and here: its first part has begun.
fn begun(n: u32) -> ZoneSim {
    let mut z = landing(n);
    act(&mut z, 1, Act::Call, 0);
    assert_eq!(fight(&z).stage(), Stage::Coming);
    act(&mut z, 1, Act::Ring, 0);
    let out = plays(&mut z, 6.1 + 8.6);
    assert_eq!(fight(&z).stage(), Stage::Hands, "{:?}", fight(&z).s);
    assert_eq!(logged(&out, "the bell"), 1);
    z
}

fn blow(z: &mut ZoneSim, by: u32, seq: u32, id: EntityId, damage: i32) -> bool {
    let h = Hit {
        seq,
        entity: id,
        damage,
        crit: false,
        knockback: [60.0, 0.0],
        hold_ms: 0,
        shooter: None,
        status: None,
        limn: None,
        strikes: false,
    };
    z.hears(PlayerId(by), &GameEvent::Hit(h));
    let out = z.take_out();
    let hit = heard(&out).any(|e| matches!(e, GameEvent::HitResolved { applied: true, .. }));
    // (What else was said is of no interest here.)
    hit
}

fn left(z: &ZoneSim, p: Part) -> f32 {
    let b = &z.foes[&p.id()].brain;
    b.hp as f32 / b.max_hp as f32
}

/// Everybody strikes whatever there is until it lets go.
fn beats(z: &mut ZoneSim, players: u32) -> Vec<Out> {
    let mut seq = 1000;
    let mut turn = 0;
    let mut all = Vec::new();
    for _ in 0..60 * 60 * 14 {
        all.extend(plays(z, DT));
        if fight(z).stage() == Stage::LetsGo {
            return all;
        }
        let g = ground(z);
        for id in 1..=players {
            turn += 1;
            if fight(z).stage() == Stage::Haul && id <= 2 {
                let side = if fight(z).s.winch[0] < 100 { 0 } else { 1 };
                stands(z, id, g.winches[side]);
                act(z, id, Act::Turn, side as u32);
            }
            if (turn / players).is_multiple_of(20) {
                for p in Part::ALL {
                    let max = z.foes[&p.id()].brain.max_hp;
                    seq += 1;
                    blow(z, id, seq, p.id(), max / 150 / players as i32);
                }
            }
        }
    }
    panic!("not in fourteen minutes: {:?}", fight(z).s);
}

#[test]
fn it_is_called_fought_and_lets_go() {
    let mut z = begun(3);
    // Its parts are where it has them, and only those of this part of the fight are up.
    let up = |z: &ZoneSim| Part::ALL.map(|p| z.foes[&p.id()].alive());
    assert_eq!(up(&z), [true, true, true, true, false, false]);
    let g = ground(&z);
    for side in 0..2 {
        let f = &z.foes[&Part::knot(side).id()];
        assert!((f.feet().x - g.mid).abs() > 100.0 && f.feet().y <= g.floor);
        assert!(f.brain.max_hp > 5000);
    }
    let out = beats(&mut z, 3);
    for line in [
        "knot 0 is undone",
        "knot 1 is undone",
        "Hands -> Haul",
        "winch 0 is home",
        "winch 1 is home",
        "Haul -> Over",
        "Over -> LetsGo",
    ] {
        assert_eq!(logged(&out, line), 1, "{line}");
    }
    assert!(logged(&out, "a winding is loose") >= 6);
    assert!(logged(&out, "ravel(s) climb out") > 0);
    assert_eq!(up(&z), [false; 6]);
    let secs = fight(&z).s.secs;
    assert!(secs > 150.0, "{secs}");
    // The world heard of it, and it can be called again.
    let told = |o: &Out| matches!(o, Out::World(PlayerId(1), GameEvent::GiantNotice { .. }));
    assert!(out.iter().filter(|o| told(o)).count() >= 10);
    plays(&mut z, 18.0);
    assert_eq!(fight(&z).stage(), Stage::Calm);
    act(&mut z, 2, Act::Call, 0);
    assert_eq!(fight(&z).stage(), Stage::Coming);
}

/// Its state goes to everybody at least every two seconds, and at once when a hand begins something.
#[test]
fn everybody_is_told() {
    let mut z = begun(2);
    let mut quiet = 0.0f32;
    let mut no = fight(&z).s.hands[0].no;
    for _ in 0..60 * 40 {
        let out = plays(&mut z, DT);
        let said = heard(&out).filter_map(|e| match e {
            GameEvent::GiantState(s) => Some(GiantSnap::clone(s)),
            _ => None,
        });
        let said: Vec<GiantSnap> = said.collect();
        quiet = if said.is_empty() { quiet + DT } else { 0.0 };
        assert!(quiet <= STATE_EVERY + 0.05);
        let now = fight(&z).s.hands[0].no;
        if now != no {
            assert_eq!(said.last().map(|s| s.hands[0].no), Some(now));
            assert!(said.last().is_some_and(|s| s.hands[0].t < 0.05));
        }
        no = now;
    }
    // Whoever comes hears at once.
    z.take_out();
    enters(&mut z, 9, Visitor::default());
    let out = z.take_out();
    assert!(heard(&out).any(|e| matches!(e, GameEvent::GiantState(_))));
}

#[test]
fn a_part_out_of_reach_takes_nothing_and_a_rush_counts_for_less() {
    let mut z = begun(1);
    let knot = Part::KnotLeft;
    assert!(
        !blow(&mut z, 1, 1, Part::Keeping.id(), 500),
        "not there yet"
    );
    let max = z.foes[&knot.id()].brain.max_hp;
    let took = |z: &mut ZoneSim, seq: u32| {
        let was = left(z, knot);
        blow(z, 1, seq, knot.id(), max / 60);
        plays(z, 0.2);
        was - left(z, knot)
    };
    let first = took(&mut z, 2);
    assert!((first - 1.0 / 60.0).abs() < 0.003, "{first}");
    let mut last = first;
    for seq in 3..20 {
        last = took(&mut z, seq);
    }
    assert!(last < first * 0.4, "{last} after {first}");
}

/// More players: more health, and the same share of it left.
#[test]
fn its_health_glides() {
    let mut z = begun(1);
    let snag = Part::SnagLeft;
    let max = z.foes[&snag.id()].brain.max_hp;
    blow(&mut z, 1, 1, snag.id(), max / 4);
    let share = left(&z, snag);
    for id in 2..=8 {
        enters(&mut z, id, Visitor::default());
        out(&mut z, id, 30.0 * id as f32);
    }
    let mut last = max;
    for _ in 0..60 * 20 {
        let out = plays(&mut z, DT);
        assert!(!heard(&out).any(|e| matches!(e, GameEvent::EnemyScale { .. })));
        let now = z.foes[&snag.id()].brain.max_hp;
        assert!(now >= last && now - last < max / 20, "{last} -> {now}");
        assert!((left(&z, snag) - share).abs() < 0.002);
        last = now;
        for id in 1..=8 {
            z.hears(PlayerId(id), &GameEvent::PlayerRespawned);
            out_again(&mut z, id);
        }
    }
    assert!(last > max * 6, "{last} of {max}");
    fn out_again(z: &mut ZoneSim, id: u32) {
        out(z, id, 30.0 * id as f32);
    }
}

#[test]
fn a_lantern_is_carried_and_a_fall_drops_it() {
    let mut z = begun(2);
    while fight(&z).s.lanterns.is_empty() {
        plays(&mut z, 0.5);
    }
    let l = fight(&z).s.lanterns[0];
    let there = V2::from_arr(l.at);
    act(&mut z, 1, Act::Take, l.id.into());
    if (there - ground(&z).lamp()).length() > 100.0 {
        assert_eq!(fight(&z).s.lanterns[0].by, None, "from afar");
    }
    stands(&mut z, 1, there);
    act(&mut z, 1, Act::Take, l.id.into());
    assert_eq!(fight(&z).s.lanterns[0].by, Some(PlayerId(1)));
    let at = ground(&z).lamp() + V2::new(170.0, -60.0);
    stands(&mut z, 1, at);
    let flame = fight(&z).s.flame;
    falls(&mut z, 1);
    // (Their game says twice that they are down.)
    z.hears(PlayerId(1), &GameEvent::PlayerDied);
    plays(&mut z, DT);
    let s = &fight(&z).s;
    assert_eq!((s.lanterns[0].by, s.lanterns[0].at[0]), (None, at.x));
    assert!(s.flame < flame && s.flame > flame - 40);
    // Whoever leaves drops it, too.
    let at = V2::from_arr(s.lanterns[0].at);
    stands(&mut z, 2, at);
    act(&mut z, 2, Act::Take, l.id.into());
    assert_eq!(fight(&z).s.lanterns[0].by, Some(PlayerId(2)));
    leaves(&mut z, 2);
    assert_eq!(fight(&z).s.lanterns[0].by, None);
}

/// Four falls alone, or everybody at once: it goes, and nothing of it stays.
#[test]
fn it_goes_when_the_lamp_is_out_or_nobody_stands() {
    let mut z = begun(1);
    for n in 0..4 {
        assert!(fight(&z).stage().fights(), "{n}");
        falls(&mut z, 1);
        plays(&mut z, 5.0);
        z.hears(PlayerId(1), &GameEvent::PlayerRespawned);
        out(&mut z, 1, 100.0);
        plays(&mut z, 0.5);
    }
    assert_eq!(fight(&z).stage(), Stage::Goes);
    assert!(z.foes.values().all(|f| !f.alive()));
    plays(&mut z, 10.0);
    assert_eq!(fight(&z).stage(), Stage::Calm);

    let mut z = begun(3);
    (1..=3).for_each(|id| falls(&mut z, id));
    let out = plays(&mut z, 3.5);
    assert_eq!(logged(&out, "nobody stands"), 1);
    assert_eq!(fight(&z).stage(), Stage::Goes);
}

fn made(from: From, unix: u64, hooks: &Hooks) -> ZoneSim {
    ZoneSim::new(
        &Content::built_in(),
        Setup {
            zone: ZONE,
            dusk: 0,
            seed: 1,
            from,
            clock: Clock { cycle: 0.0, unix },
            hooks,
            first: Visitor::default(),
        },
    )
    .expect("the landing")
}

/// A zone that is made again in the middle goes on with it, and so does one that everybody was out of for a moment.
#[test]
fn a_fight_goes_on_after_a_break_and_ends_kindly_after_a_long_one() {
    let mut z = begun(2);
    plays(&mut z, 4.0);
    let max = z.foes[&Part::SnagRight.id()].brain.max_hp;
    blow(&mut z, 1, 5, Part::SnagRight.id(), max / 5);
    let was = fight(&z).s.clone();
    let share = left(&z, Part::SnagRight);
    let kept: Kept = z.kept();
    let hooks = Hooks::default();
    for from in [
        From::Going {
            kept: &kept,
            trial: None,
            event: None,
            scale: 1,
        },
        From::Memory {
            kept: &kept,
            empty_secs: 20.0,
        },
    ] {
        let mut z = made(from, OFF + 30, &hooks);
        assert_eq!(fight(&z).s, was);
        enters(&mut z, 1, Visitor::default());
        out(&mut z, 1, 0.0);
        plays(&mut z, DT);
        assert!((left(&z, Part::SnagRight) - share).abs() < 0.01);
        assert!(z.foes[&Part::KnotLeft.id()].alive());
        plays(&mut z, 5.0);
        assert!(fight(&z).stage().fights());
    }
    let from = From::Memory {
        kept: &kept,
        empty_secs: 600.0,
    };
    let mut z = made(from, OFF + 630, &hooks);
    enters(&mut z, 1, Visitor::default());
    plays(&mut z, 1.0);
    assert_eq!(fight(&z).stage(), Stage::Calm);
    assert!(z.foes.values().all(|f| !f.alive()));
}

/// By the clock it comes once for each of its times, if somebody is there.
#[test]
fn it_comes_by_the_clock_once() {
    let at = 1_000_000 * 7200;
    let mut z = fresh(ZONE, 0, at + 5, None);
    plays(&mut z, 5.0);
    assert_eq!(fight(&z).stage(), Stage::Calm, "nobody is here");
    enters(&mut z, 1, Visitor::default());
    out(&mut z, 1, 0.0);
    plays(&mut z, 0.1);
    let s = &fight(&z).s;
    assert!(s.by.is_none() && s.stage == Stage::Coming.num());
    assert_eq!(s.slot, 1_000_000);
    // Whoever had a look goes again. It is on its way while they are gone, and still waits for whoever comes later.
    let kept = z.kept();
    for (empty, left) in [(60.0, Some(60.0)), (150.0, Some(3.0)), (400.0, None)] {
        let from = From::Memory {
            kept: &kept,
            empty_secs: empty,
        };
        let mut z = made(from, at + 5 + empty as u64, &Hooks::default());
        enters(&mut z, 1, Visitor::default());
        out(&mut z, 1, 0.0);
        plays(&mut z, 0.1);
        let s = &fight(&z).s;
        assert_eq!((s.stage, s.slot), (Stage::Coming.num(), 1_000_000));
        let t = left.unwrap_or(COMING);
        assert!((s.t - t).abs() < 0.5, "{empty}: {} s", s.t);
    }
    // Once it has come up, that was it for this time.
    act(&mut z, 1, Act::Ring, 0);
    plays(&mut z, 16.0);
    assert!(fight(&z).stage().fights());
    let kept = z.kept();
    let from = From::Memory {
        kept: &kept,
        empty_secs: 300.0,
    };
    let mut z = made(from, at + 400, &Hooks::default());
    enters(&mut z, 1, Visitor::default());
    out(&mut z, 1, 0.0);
    plays(&mut z, 1.0);
    assert_eq!(fight(&z).stage(), Stage::Calm);
    // (But whoever calls it is heard.)
    act(&mut z, 1, Act::Call, 0);
    assert_eq!(fight(&z).stage(), Stage::Coming);
}

#[test]
fn ravels_go_for_whoever_turns_a_winch() {
    let mut z = begun(2);
    z.giant_dev(&["next"]).unwrap();
    for _ in 0..200 {
        plays(&mut z, 0.1);
        if fight(&z).stage() == Stage::Haul {
            break;
        }
    }
    assert_eq!(fight(&z).stage(), Stage::Haul);
    let g = ground(&z);
    stands(&mut z, 1, g.winches[1]);
    out(&mut z, 2, -60.0);
    act(&mut z, 1, Act::Turn, 1);
    let mut out_n = 0;
    for _ in 0..90 {
        plays(&mut z, 0.1);
        let up = |f: &&crate::zone_sim::Foe| f.alive() && f.brain.def.key == "ravel";
        out_n = out_n.max(z.foes.values().filter(up).count());
    }
    assert!(out_n > 0);
    let up = z
        .foes
        .values()
        .filter(|f| f.alive() && f.brain.def.key == "ravel");
    let near = up.filter(|f| f.feet().x > g.mid + 120.0).count();
    assert!(near > 0, "they are on their way to the right");
    assert!(fight(&z).s.winch[1] > 10);
}

/// What nobody honest sends changes nothing.
#[test]
fn nonsense_is_not_heard() {
    let mut z = begun(1);
    enters(&mut z, 2, Visitor::default());
    let before = fight(&z).s.clone();
    z.take_out();
    for id in [2, 77] {
        for act in 0..=255 {
            let ev = GameEvent::GiantAct {
                act,
                arg: u32::MAX,
                pos: [f32::NAN; 2],
            };
            z.hears(PlayerId(id), &ev);
        }
    }
    assert_eq!(fight(&z).s, before);
    assert!(z.take_out().is_empty());
    // Elsewhere there is no giant.
    let mut other = fresh("rootwound", 0, OFF, None);
    party(&mut other, 1);
    act_(&mut other);
    assert!(other.giant().is_none() && other.kept().giant.is_none());
    fn act_(z: &mut ZoneSim) {
        z.hears(
            PlayerId(1),
            &GameEvent::GiantAct {
                act: 1,
                arg: 0,
                pos: [0.0; 2],
            },
        );
    }
}

/// `cargo test --release -p coop-sim giant -- --ignored --nocapture a_step_of_the_fight_costs`
#[test]
#[ignore = "a measurement"]
fn a_step_of_the_fight_costs() {
    println!(
        "players: part of the fight, us a step: mean, 99 %, 99.9 %, worst; states said a second"
    );
    for n in [1u32, 8, 30] {
        let mut z = begun(n);
        for stage in [Stage::Hands, Stage::Haul, Stage::Over] {
            while fight(&z).stage() != stage {
                z.giant_dev(&["next"]).unwrap();
                plays(&mut z, 0.2);
                let g = z.giant.as_mut().unwrap();
                g.fight.s.t = g.fight.s.t.max(4.0);
            }
            let (mut times, mut said) = (Vec::new(), 0);
            for i in 0..60 * 30u32 {
                // (At 20 Hz, as they come in; they run about.)
                if i % 3 == 0 {
                    for id in 1..=n {
                        let x = 330.0 * ((i as f32 / 60.0) * 0.7 + id as f32).sin();
                        out(&mut z, id, x);
                    }
                }
                let cycle = f64::from(i) * f64::from(DT);
                let t = std::time::Instant::now();
                z.tick(DT, Clock { cycle, unix: OFF });
                times.push(t.elapsed().as_nanos() as u64);
                let o = z.take_out();
                said += heard(&o)
                    .filter(|e| matches!(e, GameEvent::GiantState(_)))
                    .count();
            }
            times.sort_unstable();
            let us = |p: usize| times[(times.len() - 1) * p / 1000] as f64 / 1000.0;
            let mean = times.iter().sum::<u64>() as f64 / times.len() as f64 / 1000.0;
            println!(
                "{n:>3}: {stage:?} {mean:.1} {:.1} {:.1} {:.1}; {:.1}",
                us(990),
                us(999),
                us(1000),
                said as f32 / 30.0
            );
        }
    }
}

/// One alone, with a usual weapon, gets a hand away from the lamp before it closes over it.
#[test]
fn a_hand_after_the_lamp_is_struck_away_by_one() {
    let mut z = begun(1);
    // (What a usual player does in a second, by how many of those seconds a whole knot takes.)
    let knot = z.foes[&Part::KnotLeft.id()].brain.max_hp;
    let second = knot as f32 / 34.0 / crate::giant::crew::health(1.0);
    let mut seq = 0;
    for _ in 0..20 {
        if fight(&z).stage() != Stage::Over {
            z.giant_dev(&["next"]).unwrap();
            plays(&mut z, 2.0);
        }
    }
    assert_eq!(fight(&z).stage(), Stage::Over);
    for _ in 0..240 {
        for side in 0..2 {
            if Does::from_num(fight(&z).s.hands[side].does) == Does::Reach {
                let p = Part::knot(side);
                let max = z.foes[&p.id()].brain.max_hp;
                assert!(max < knot / 4, "{max} of {knot}");
                let x =
                    pose::hand(side, &fight(&z).s.hands[side]).at(&ground(&z)).x - ground(&z).mid;
                out(&mut z, 1, x);
                seq += 1;
                blow(&mut z, 1, seq, p.id(), (second * 0.5) as i32);
            }
        }
        let out = plays(&mut z, 0.5);
        assert_eq!(logged(&out, "closes over the lamp"), 0);
        if logged(&out, "struck away") > 0 {
            return;
        }
    }
    panic!("none reached for it: {:?}", fight(&z).s);
}

/// On its way when everybody left, and the world rested: it isn't here any more, and its time is still to come.
#[test]
fn a_rest_gives_the_hour_back() {
    let at = 1_000_000 * 7200;
    let mut z = fresh(ZONE, 0, at + 5, None);
    enters(&mut z, 1, Visitor::default());
    out(&mut z, 1, 0.0);
    plays(&mut z, 0.1);
    let s = crate::giant::given_up(&fight(&z).s);
    assert_eq!((s.stage, s.slot), (Stage::Calm.num(), 999_999));
    act(&mut z, 1, Act::Ring, 0);
    plays(&mut z, 16.0);
    assert_eq!(crate::giant::given_up(&fight(&z).s).slot, 1_000_000);
}
