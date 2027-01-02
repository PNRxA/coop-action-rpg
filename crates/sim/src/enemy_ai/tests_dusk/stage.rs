//! What the Plumbless kinds and those of the Eaves are tried out on. (The game's `logic/foes_dodged.rs` has a player on it too,
//! moved by the real controller: this file is a module of both, so it takes its names from its parent.)

use super::{
    AttackId, BrainEvent, Daylight, EnemyBrain, Footing, Mode, Projectile, Rect, Sense, Step, V2,
    catalog, projectile_def, projectile_id,
};

pub const DT: f32 = 1.0 / 60.0;

pub fn side(dir: f32) -> V2 {
    V2::new(dir * 150.0, -90.0)
}

pub fn brain(key: &str) -> EnemyBrain {
    EnemyBrain::new(catalog().by_name(key).unwrap(), V2::ZERO, 1)
}

/// Floors, walls and gates; integrates the brain's `Drive` like the node does and flies its shots.
pub struct World {
    pub pos: V2,
    pub vel: V2,
    pub on_floor: bool,
    pub wall: i8,
    pub span: (f32, f32),
    pub solids: Vec<Rect>,
    pub platforms: Vec<Rect>,
    pub gates: Vec<Rect>,
    pub allies: Vec<(u32, V2)>,
    pub partner: Option<V2>,
    pub players: u32,
    pub shots: Vec<Projectile>,
    /// The shared clock, and the zone's lamps (none unless a test puts some there).
    pub clock: f64,
    pub day: Option<Daylight>,
}

impl World {
    /// Flat ground at y = 0.
    pub fn at(pos: V2) -> Self {
        Self {
            pos,
            vel: V2::ZERO,
            on_floor: pos.y >= 0.0,
            wall: 0,
            span: (-2000.0, 2000.0),
            solids: vec![Rect::new(-3000.0, 0.0, 6000.0, 64.0)],
            platforms: Vec::new(),
            gates: Vec::new(),
            allies: Vec::new(),
            partner: None,
            players: 1,
            shots: Vec::new(),
            // (`testing::TODAY`: this file is also part of the game's tests.)
            clock: 1_800_000_000.5,
            day: None,
        }
    }

    pub fn arena() -> Self {
        let half = catalog()
            .by_name("counterpoise")
            .unwrap()
            .ai
            .boss
            .arena_half;
        let mut w = Self::at(V2::ZERO);
        w.span = (-half, half);
        w
    }

    pub fn footing(&self) -> Footing<'_> {
        Footing {
            solids: &self.solids,
            platforms: &self.platforms,
            gates: &self.gates,
            span: self.span,
        }
    }

    pub fn step(&mut self, b: &mut EnemyBrain, targets: &[V2]) -> Vec<BrainEvent> {
        self.clock += f64::from(DT);
        let half = b.size().x / 2.0;
        let ahead = self.pos + V2::new(f32::from(b.facing) * (half + 3.0), 0.0);
        let d = {
            let f = self.footing();
            let mut s = Sense::new(DT, self.pos, targets);
            s.vel = self.vel;
            s.on_floor = self.on_floor;
            s.wall = self.wall;
            s.ledge = self.on_floor && f.floor_below(ahead, 8.0).is_none();
            s.players = self.players;
            s.allies = &self.allies;
            s.partner = self.partner;
            s.light = self.day.as_ref();
            (s.clock, s.time) = (self.clock, self.clock);
            s.footing = b.def.needs_footing().then_some(f);
            b.tick(&s)
        };
        if let Some(p) = d.snap {
            self.pos = p;
        }
        self.vel.x = d.vx;
        if let Some(vy) = d.vy {
            self.vel.y = vy;
        }
        if d.gravity {
            self.vel.y = (self.vel.y + 900.0 * DT).min(400.0);
        }
        let fall = self.vel.y * DT;
        let floor = self.footing().floor_below(self.pos, fall.max(0.0) + 0.01);
        self.pos += self.vel * DT;
        self.on_floor = false;
        if let Some(y) = floor.filter(|y| self.vel.y >= 0.0 && self.pos.y >= *y) {
            self.pos.y = y;
            self.vel.y = 0.0;
            self.on_floor = true;
        }
        self.wall = 0;
        if self.pos.x - half <= self.span.0 {
            self.pos.x = self.span.0 + half;
            self.wall = -1;
        } else if self.pos.x + half >= self.span.1 {
            self.pos.x = self.span.1 - half;
            self.wall = 1;
        }
        let ev = std::mem::take(&mut b.events);
        if let Some(d) = &mut self.day {
            d.tick(DT, self.clock, |l| targets.iter().any(|t| l.wakes(*t)));
            for e in &ev {
                let on = |i: &u8| usize::from(*i);
                match e {
                    BrainEvent::CapLamp { lamp, secs, blows } => {
                        d.lamps_mut()[on(lamp)].put_cap(*secs, *blows);
                    }
                    BrainEvent::UncapLamp { lamp } => {
                        if let Some(l) = d.lamps_mut().get_mut(on(lamp)) {
                            l.take_cap();
                        }
                    }
                    _ => {}
                }
            }
        }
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
        let floor = [Rect::new(-3000.0, 0.0, 6000.0, 64.0)];
        self.shots
            .retain_mut(|p| p.step(DT, &floor) == Step::Flying);
        ev
    }

    /// Steps until `done`, at most `secs`; every event on the way.
    pub fn until(
        &mut self,
        b: &mut EnemyBrain,
        targets: &[V2],
        secs: f32,
        done: impl Fn(&EnemyBrain) -> bool,
    ) -> Vec<BrainEvent> {
        let mut all = Vec::new();
        for _ in 0..(secs / DT) as u32 {
            all.extend(self.step(b, targets));
            if done(b) {
                return all;
            }
        }
        panic!(
            "{}: not reached in {secs} s ({:?} {:?})",
            b.def.key, b.mode, b.n
        );
    }
}

pub fn player(feet: V2) -> Rect {
    Rect::from_feet(feet, 10.0, 26.0)
}

pub fn telegraphs(evs: &[BrainEvent]) -> Vec<(AttackId, f32)> {
    evs.iter()
        .filter_map(|e| match e {
            BrainEvent::Telegraph { attack, secs, .. } => Some((*attack, *secs)),
            _ => None,
        })
        .collect()
}

pub fn fired(evs: &[BrainEvent], key: &str) -> Vec<(V2, V2)> {
    let id = projectile_id(key);
    assert_ne!(id, 0, "{key} exists");
    evs.iter()
        .filter_map(|e| match e {
            BrainEvent::Fire { kind, pos, vel, .. } if *kind == id => Some((*pos, *vel)),
            _ => None,
        })
        .collect()
}

pub const LIVE: fn(&EnemyBrain) -> bool = |b| b.mode == Mode::Attack;
pub const OVER: fn(&EnemyBrain) -> bool = |b| b.mode == Mode::Recover;

pub fn boss() -> EnemyBrain {
    brain("counterpoise")
}

/// A fight on in `phase`, about to start `attack` on `target`.
pub fn boss_at(phase: u8, attack: AttackId, target: V2) -> (EnemyBrain, World) {
    let mut b = boss();
    b.phase = phase;
    b.facing = if target.x >= 0.0 { 1 } else { -1 };
    b.k = 1;
    let aim = if attack == AttackId::Pan {
        V2::new(f32::from(b.facing) * b.def.ai.boss.pan_at, 0.0)
    } else {
        target
    };
    (b.mode, b.n, b.t, b.aim) = (Mode::Windup, attack, 1.0, aim);
    (b, World::arena())
}
