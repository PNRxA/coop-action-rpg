use super::stage::*;
use crate::enemy_ai::defs::mix;
use crate::math::V2;
use crate::trials::{RunId, TrialKind};
use crate::zone_sim::{From, Hooks, Kept, Out, ScheduleCfg};
use coop_protocol::{
    AnimState, EnemyAi, EntityId, EntityState, EventSnap, GameEvent, Hit, HitStatus, Limn,
    PlayerId, PlayerState, Shooter, TrialSnap, Visitor,
};

/// Numbers nobody honest sends, and some they do.
struct Dice(u32);

impl Dice {
    fn n(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9);
        mix(self.0)
    }

    fn pick<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.n() as usize % all.len()]
    }

    fn f(&mut self) -> f32 {
        let x = (self.n() % 4000) as f32 - 500.0;
        self.pick(&[
            x,
            x,
            x,
            0.0,
            -0.0,
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::MAX,
            f32::MIN,
            f32::MIN_POSITIVE,
            1e5,
            -1e5,
            1e9,
        ])
    }

    fn v(&mut self) -> [f32; 2] {
        [self.f(), self.f()]
    }

    fn u(&mut self) -> u32 {
        let x = self.n() % 40;
        self.pick(&[
            x,
            x,
            x,
            0,
            1,
            900,
            905,
            920,
            5000,
            5999,
            u32::MAX,
            u32::MAX - 1,
        ])
    }

    fn i(&mut self) -> i32 {
        let x = (self.n() % 500) as i32;
        self.pick(&[x, x, 0, -1, i32::MIN, i32::MAX, 1_000_000])
    }

    fn b(&mut self) -> u8 {
        (self.n() >> 7) as u8
    }

    fn event(&mut self) -> GameEvent {
        let (yes, seq) = (self.n().is_multiple_of(2), self.u());
        match self.n() % 14 {
            0..=4 => GameEvent::Hit(Hit {
                seq: self.pick(&[seq, self.0 % 100_000]),
                entity: EntityId(self.u()),
                damage: self.i(),
                crit: yes,
                knockback: self.v(),
                hold_ms: self.b(),
                shooter: yes.then(|| Shooter {
                    from: self.v(),
                    stagger_pct: self.b(),
                }),
                status: (self.n().is_multiple_of(2)).then(|| HitStatus {
                    status: self.b() % 10,
                    secs: self.f(),
                    power: self.i(),
                    stacks: self.b(),
                }),
                limn: (self.n().is_multiple_of(2)).then(|| Limn {
                    secs: self.f(),
                    more: self.b(),
                }),
                strikes: yes,
            }),
            5 => GameEvent::Lure {
                pos: self.v(),
                radius: self.f(),
                secs: self.f(),
                small: yes,
            },
            6 => GameEvent::Visits(Visitor {
                novice: yes,
                spared: !yes,
                windups: self.f(),
            }),
            7 => GameEvent::PropChanged {
                id: match self.n() % 4 {
                    0 => format!("rootwound/gate{}", self.n() % 4),
                    1 => format!("rootwound/lever{}", self.n() % 4),
                    2 => "x".repeat(self.n() as usize % 5000),
                    _ => format!("sounding/vote/{}", self.n()),
                },
                state: self.b(),
            },
            8 => GameEvent::ProjectileGone {
                by: self.pick(&[PlayerId::ZONE, PlayerId(1)]),
                seq: self.u(),
                struck: yes,
            },
            9 => self.pick(&[0, 1, 2]).into_event(seq),
            10 => GameEvent::TrialAct {
                act: self.b() % 7,
                arg: self.u(),
                pos: self.v(),
            },
            11 => GameEvent::WorldEventPoints {
                slot: u64::from(self.pick(&[0, seq])),
                amount: self.n() as u16,
            },
            12 => GameEvent::HazardTriggered {
                id: format!("rootwound/crumble{}", self.n() % 9),
            },
            _ => {
                let n = [self.f(), self.f(), self.f()];
                let words = [
                    "spawn shellgrub",
                    "put",
                    "phase",
                    "kill",
                    "freeze",
                    "event vigil start",
                    "event hunt start rootwound",
                    "event vigil advance",
                    "event vigil end",
                    "trialtime",
                    "trial_rules",
                    "\u{202e}",
                    "",
                ];
                let word = self.pick(&words);
                GameEvent::Dev {
                    line: format!("{word} {} normal here {} {}", n[0], n[1], n[2]),
                }
            }
        }
    }
}

trait IntoEvent {
    fn into_event(self, seq: u32) -> GameEvent;
}

impl IntoEvent for i32 {
    fn into_event(self, seq: u32) -> GameEvent {
        match self {
            0 => GameEvent::PlayerDied,
            1 => GameEvent::PlayerRevived {
                by: PlayerId(seq),
                hp: -5,
            },
            _ => GameEvent::PlayerRespawned,
        }
    }
}

#[test]
fn nothing_anybody_says_does_harm() {
    let trials = TrialKind::ALL.map(|k| RunId::new(k, 7, 30, 0).zone_id());
    let levels = ["rootwound", "sough_arena", "false_harbour", "mossgate_walk"];
    let levels = levels.map(str::to_owned);
    for (n, zone) in levels.into_iter().chain(trials).enumerate() {
        let mut d = Dice(n as u32);
        let kind = if n == 0 { "vigil" } else { "rush" };
        let hooks = Hooks {
            event: ScheduleCfg::from_flag(&format!("{kind}@{zone}:600")),
            ..Default::default()
        };
        let mut s = Stage::of(setup(&zone, From::Fresh, &hooks));
        for i in 0..6000 {
            let id = PlayerId(d.pick(&[1, 2, 3, 4, u32::MAX]));
            match d.n() % 8 {
                0 if i % 11 == 0 => s.z.leaves(id),
                0 | 1 => {
                    let v = Visitor {
                        windups: d.f(),
                        ..Default::default()
                    };
                    s.z.enters(id, v);
                }
                2 => {
                    let st = PlayerState {
                        pos: d.v(),
                        vel: d.v(),
                        hp: d.i(),
                        anim: d.pick(&[AnimState::Idle, AnimState::Dead, AnimState::Downed]),
                        flags: d.b(),
                        wisp: Some([i16::MIN, i16::MAX]),
                        ..Default::default()
                    };
                    s.z.state(id, &st);
                }
                3 if i % 7 == 0 => s.z.set_dusk(d.b()),
                3 if i % 5 == 0 => s.z.rests(Some(id)),
                _ => {
                    let ev = d.event();
                    s.z.hears(id, &ev);
                }
            }
            if i % 3 == 0 {
                s.step();
            }
            s.said.clear();
            for e in s.z.states(false) {
                assert!(e.pos.iter().chain(&e.vel).all(|x| x.is_finite()), "{e:?}");
                assert!(e.hp <= e.max_hp && e.max_hp > 0, "{e:?}");
            }
        }
        assert!(!s.z.people.contains_key(&PlayerId::ZONE));
        assert!(s.z.props.len() <= 1100 && s.z.props.keys().all(|k| k.len() <= 64));
        let again = s.goes_on();
        assert_eq!(again.z.foes.len(), s.z.foes.len());
    }
}

/// More than anybody lands is not answered, and what is remembered of it doesn't grow.
#[test]
fn a_flood_is_not_answered_without_end() {
    let mut s = Stage::fresh("rootwound");
    s.enters(1, V2::new(24.0, 24.0));
    s.enters(2, V2::new(24.0, 24.0));
    let id = s.first(|f| f.alive());
    s.foe_mut(id).brain.max_hp = i32::MAX;
    s.foe_mut(id).brain.hp = i32::MAX;
    let mut answers = 0;
    let mut seq = 0;
    for _ in 0..60 {
        for _ in 0..1000 {
            seq += 1;
            s.hears(1, GameEvent::Hit(blow(seq, id)));
        }
        s.step();
        answers += s
            .said
            .iter()
            .filter(|o| matches!(o, Out::Answer(..)))
            .count();
        s.said.clear();
    }
    assert!((2000..2600).contains(&answers), "{answers}");
    s.hit(2, id, 1);
    s.step();
    assert_eq!(
        s.count(|e| matches!(
            e,
            GameEvent::HitResolved {
                attacker: PlayerId(2),
                ..
            }
        )),
        1
    );
    for i in 0..5000 {
        let lure = GameEvent::Lure {
            pos: [i as f32, 0.0],
            radius: 50.0,
            secs: 1e9,
            small: false,
        };
        s.hears(1, lure);
        let id = format!("sounding/vote/{i}");
        s.hears(1, GameEvent::PropChanged { id, state: 1 });
    }
    assert!(s.z.people[&PlayerId(1)].decoys.len() <= 8 && s.z.props.len() <= 1024);
    for _ in 0..3000 {
        s.z.fire(EntityId(id), 2, V2::new(100.0, 100.0), V2::ZERO, 1.0);
    }
    assert!(s.z.shots().len() <= 512);
}

/// What was kept may be of another version, or broken.
#[test]
fn a_senseless_snapshot_makes_a_zone_all_the_same() {
    let mut d = Dice(77);
    for i in 0..400u32 {
        let mut entities = Vec::new();
        for _ in 0..30 {
            entities.push(EntityState {
                id: EntityId(d.u()),
                kind: (d.n() % 90) as u16,
                pos: d.v(),
                vel: d.v(),
                facing: d.b() as i8,
                hp: d.i(),
                max_hp: d.i(),
                elite: d.b() % 9,
                shield: d.b(),
                ai: EnemyAi {
                    mode: d.b() % 14,
                    t: d.f(),
                    cd: d.f(),
                    aim: d.v(),
                    n: d.b() % 80,
                    k: d.b(),
                    r: d.b(),
                    phase: d.b(),
                    meter: d.b(),
                    w: d.b(),
                    spot: Some(d.v()),
                },
                status: d.n() as u16,
                status_secs: [d.b(); 8],
                status_power: [d.n() as u16; 8],
                ..Default::default()
            });
        }
        let kept = Kept {
            entities,
            props: [("rootwound/gate0".to_owned(), d.b())].into(),
            seed: 0,
            event: Some(EventSnap {
                slot: u64::from(d.u()),
                kind: d.b() % 5,
                progress: d.n() as u16,
                goal: d.pick(&[0, 5, u16::MAX]),
                participants: d.n() as u16,
                done: d.b() > 200,
            }),
            giant: None,
            haul: None,
        };
        let trial = TrialSnap {
            kind: d.b() % 4,
            phase: d.b() % 6,
            secs: d.f(),
            falls: d.b().into(),
            party: d.b(),
            carrier: Some(PlayerId(d.u())),
            item: d.v(),
            meter: d.b(),
            open: d.n(),
            timers: vec![d.n() as u16; d.n() as usize % 300],
            stage: d.b(),
            size: d.b(),
            stage_at: d.f(),
            misses: d.b().into(),
        };
        let from = if i % 2 == 0 {
            From::Memory {
                kept: &kept,
                empty_secs: d.f(),
            }
        } else {
            From::Going {
                kept: &kept,
                trial: Some(&trial),
                event: None,
                scale: d.b(),
            }
        };
        let hooks = Default::default();
        let kind = TrialKind::ALL[i as usize / 10 % 3];
        let run = RunId::new(kind, 7, 30, 0).zone_id();
        let zone = [
            "rootwound",
            "sough_arena",
            "great_balance",
            "false_harbour",
            &run,
        ];
        let mut s = Stage::of(setup(zone[i as usize / 2 % 5], from, &hooks));
        s.enters(1, V2::new(100.0, 100.0));
        s.plays(1.0);
    }
}

#[test]
fn there_is_no_zone_of_a_made_up_name() {
    let c = crate::content::Content::built_in();
    let hooks = plain();
    for id in ["", "nowhere", "lodge-0", "trial-", "sounding-x", "\0"] {
        let z = crate::zone_sim::ZoneSim::new(&c, setup(id, From::Fresh, &hooks));
        assert!(z.is_none(), "{id}");
    }
}
