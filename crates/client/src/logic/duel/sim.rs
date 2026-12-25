//! Two bots with the real movement, blades, quivers and focuses, on a flat ring, with the delay of a
//! network between them: how long a round lasts and which classes win how often. The numbers in
//! `weights.rs` are set from this; the tables for docs/DUELS.md are printed by
//! `cargo test -p coop-client --lib duel::sim -- --nocapture`.

use std::collections::VecDeque;

use coop_protocol::{DuelRing, DuelRules};

use super::bot::{Bot, Habit, View};
use super::weights::{self, Kind};
use super::{FULL, How, Stance, cost, judge, safe_secs};
use crate::logic::access::AimAssist;
use crate::logic::kit::kit;
use crate::logic::magic::{self, BoltStep, Focus, MagicDef, Smoulder, Wisp};
use crate::logic::math::{Rect, V2};
use crate::logic::movement::{AttackDir, Contacts, Controller, MoveInput};
use crate::logic::ranged::{self, Flight, RangedDef, Shooter, Step, Target};
use crate::logic::stats::{CombatProfile, StatBlock, WeaponClass};

const DT: f32 = 1.0 / 60.0;
/// What a fighter sees of the other is this old (interpolation and a short way), and a blow takes
/// this long to arrive.
const SEEN: usize = 7;
const ARRIVES: usize = 2;
const WINDOW: f32 = 0.1;
const RING: DuelRing = DuelRing {
    x0: -152.0,
    x1: 152.0,
    y: 0.0,
};

fn floor() -> Rect {
    Rect::new(-600.0, 0.0, 1200.0, 64.0)
}

enum Hands {
    Blade,
    Shoots {
        d: &'static RangedDef,
        tune: ranged::Tune,
        s: Shooter,
        fleet: f32,
    },
    Casts {
        d: &'static MagicDef,
        tune: magic::Tune,
        f: Focus,
        wisp: Option<Wisp>,
        lit: Vec<Smoulder>,
        knots: Vec<f32>,
        bite: f32,
    },
}

/// Something in the air: (flight, falling coal or none, share, kind).
struct Air {
    f: Flight,
    coal: Option<magic::Bolt>,
    share: f32,
    kind: Kind,
    hit: bool,
}

struct Blow {
    kind: Kind,
    weight: u16,
    from: f32,
    at: usize,
}

struct Fighter {
    class: WeaponClass,
    /// The duel is to hits.
    hits: bool,
    p: CombatProfile,
    c: Controller,
    contacts: Contacts,
    pos: V2,
    vel: V2,
    trail: VecDeque<V2>,
    hands: Hands,
    air: Vec<Air>,
    out: Vec<Blow>,
    bot: Bot,
    swung: u32,
    light: u16,
    since_dash: f32,
    since_hurt: f32,
    input: MoveInput,
    dealt: u32,
    /// Blows taken, dodged, deflected.
    met: [u32; 3],
}

impl Fighter {
    fn new(class: WeaponClass, x: f32, seed: u32) -> Self {
        let p = CombatProfile::new(&StatBlock::default(), Some(class));
        let mut c = Controller::default();
        c.facing = if x < 0.0 { 1 } else { -1 };
        c.ranged = class.is_far();
        c.params.attack_cooldown = p.weapon.cooldown;
        c.params.attack_time = p.attack_time;
        c.params.attack_active = p.attack_time * 0.46;
        c.params.attack_reach = p.weapon.reach;
        c.params.combo_len = p.weapon.combo;
        let hands = if let Some(d) = ranged::ranged(class) {
            Hands::Shoots {
                d,
                tune: ranged::Tune::new(class, &p, 1.0, 0.15),
                s: Shooter::new(p.weapon.combo),
                fleet: 0.0,
            }
        } else if let Some(d) = magic::magic(class) {
            Hands::Casts {
                d,
                tune: magic::Tune::new(class, &p, 1.0, 0.15),
                f: Focus::default(),
                wisp: None,
                lit: Vec::new(),
                knots: Vec::new(),
                bite: 0.0,
            }
        } else {
            Hands::Blade
        };
        let pos = V2::new(x, 0.0);
        Self {
            class,
            hits: false,
            p,
            c,
            contacts: Contacts {
                on_floor: true,
                wall: 0,
            },
            pos,
            vel: V2::ZERO,
            trail: std::iter::repeat_n(pos, SEEN).collect(),
            hands,
            air: Vec::new(),
            out: Vec::new(),
            bot: Bot::new(seed, Habit::default()),
            swung: 0,
            light: FULL,
            since_dash: 9.0,
            since_hurt: 9.0,
            input: MoveInput::default(),
            dealt: 0,
            met: [0; 3],
        }
    }

    fn seen(&self) -> V2 {
        *self.trail.front().unwrap()
    }

    fn body(&self) -> Rect {
        Rect::from_feet(self.seen(), 10.0, 26.0)
    }

    fn view(&self, them: &Fighter) -> View {
        let chest = self.pos + V2::new(0.0, -13.0);
        let shot = them
            .air
            .iter()
            .filter(|a| !a.hit && (chest.x - a.f.pos.x) * a.f.vel.x > 0.0)
            .map(|a| a.f.pos)
            .chain(match &them.hands {
                Hands::Casts { wisp, .. } => wisp.as_ref().filter(|w| !w.home).map(|w| w.pos),
                _ => None,
            })
            .min_by(|a, b| (*a - chest).length().total_cmp(&(*b - chest).length()));
        let (ready, draw, lit, bright, wisp) = match &self.hands {
            Hands::Blade => (
                self.c.attack_ready(),
                Some(if self.c.charged() { 1.0 } else { 0.0 }),
                0,
                false,
                None,
            ),
            Hands::Shoots { d, s, .. } => (s.ready(), s.draw(d), 0, false, None),
            Hands::Casts {
                d,
                f,
                lit,
                knots,
                wisp,
                ..
            } => (
                f.ready(),
                f.charge(&d.focus).filter(|c| *c > 0.1),
                lit.len() + knots.len(),
                f.glow.bright(&d.glow),
                wisp.as_ref().filter(|w| !w.home).map(|w| w.pos),
            ),
        };
        View {
            class: Some(self.class),
            ring: RING,
            me: self.pos,
            on_floor: self.contacts.on_floor,
            them: them.seen(),
            reach: 30.0 * self.p.weapon.reach + 6.0,
            ready,
            draw,
            lit,
            bright,
            wisp,
            shot,
        }
    }

    fn strike(&mut self, kind: Kind, share: f32, from: f32) {
        let i = WeaponClass::ALL.iter().position(|c| *c == self.class);
        let k = FACTORS.with_borrow(|f| f[i.unwrap()]);
        let weight = if self.hits && !kind.small() {
            f32::from(weights::hit(Some(self.class), kind))
        } else {
            f32::from(weights::blow(Some(self.class), kind, share)) * k
        };
        self.out.push(Blow {
            kind,
            weight: weight.round().max(1.0) as u16,
            from,
            at: ARRIVES,
        });
    }

    fn step(&mut self, input: MoveInput, them: &Fighter) {
        let foe = them.body();
        let was = std::mem::replace(&mut self.input, input);
        self.since_dash += DT;
        self.since_hurt += DT;
        let (vel, ev) = self.c.step(DT, &input, self.contacts, self.vel);
        self.vel = vel;
        if self.c.is_dashing() {
            self.since_dash = 0.0;
        }
        if let Some((r, dir)) = self.c.attack_hitbox(self.pos)
            && self.swung != self.c.swing_id()
            && r.intersects(&foe)
        {
            self.swung = self.c.swing_id();
            let kind = if self.c.swing_heavy() {
                Kind::Heavy
            } else if dir == AttackDir::Down {
                Kind::Down
            } else {
                Kind::Swing
            };
            self.strike(kind, 1.0, self.pos.x);
            self.c.on_hit_landed(dir, &mut self.vel);
        } else if ev.heavy {
            // What the heavy sends ahead (or stirs up around it).
            let sp = kit().special(self.class);
            let far = if sp.speed > 0.0 { sp.range } else { sp.radius };
            let d = foe.center() - (self.pos + V2::new(0.0, -13.0));
            let ahead = sp.speed <= 0.0 || d.x * f32::from(self.c.facing) > 0.0;
            if ahead && far > 0.0 && d.x.abs() < far + 5.0 && d.y.abs() < 24.0 {
                self.strike(Kind::Special, 1.0, self.pos.x);
            }
        }
        self.pos += self.vel * DT;
        if self.pos.y >= 0.0 {
            self.pos.y = 0.0;
            self.vel.y = self.vel.y.min(0.0);
        }
        self.pos.x = self.pos.x.clamp(-190.0, 190.0);
        self.contacts.on_floor = self.pos.y >= 0.0 && self.vel.y >= 0.0;
        self.weapon(input, was, ev.dashed, them);
        self.trail.push_back(self.pos);
        self.trail.pop_front();
    }

    fn weapon(&mut self, input: MoveInput, was: MoveInput, dashed: bool, them: &Fighter) {
        let foe = them.body();
        let solids = [floor()];
        let (class, facing) = (self.class, self.c.facing);
        let free = !self.c.busy();
        let on_floor = self.contacts.on_floor;
        let button = input.attack_held || input.attack_pressed;
        let aim = ranged::keys_aim(input.x, input.up, input.down, on_floor, facing);
        let grip = self.pos + ranged::muzzle(aim, facing);
        let target = [Target {
            id: 1,
            center: foe.center(),
            vel: them.vel,
        }];
        let mut blows: Vec<(Kind, f32, f32)> = Vec::new();
        match &mut self.hands {
            Hands::Blade => {}
            Hands::Shoots { d, tune, s, fleet } => {
                *fleet = if dashed || self.c.is_dashing() {
                    d.fleet_secs
                } else {
                    (*fleet - DT).max(0.0)
                };
                let t = ranged::Trigger {
                    pressed: input.attack_pressed,
                    held: button,
                    rapid: false,
                    free,
                    dashed,
                    still: on_floor && self.vel.x.abs() < 5.0,
                };
                let e = s.step(d, tune, t, DT);
                self.c.aim_speed = if s.draw(d).is_some() {
                    d.draw_move_pct / 100.0
                } else {
                    1.0
                };
                if let Some(l) = e.loose {
                    let speed = ranged::launch_speed(d, l.draw, l.full);
                    let mut f = Flight::new(class, l.full, grip, aim * speed, 1.0).unwrap();
                    let bent = ranged::assist(&f, aim, &target, &solids, AimAssist::Normal);
                    let dir = bent.map_or_else(
                        || ranged::turned(aim, -d.loft_deg * aim.x.signum()),
                        |a| a.dir,
                    );
                    for i in 0..l.count {
                        let off = f32::from(i) - f32::from(l.count - 1) / 2.0;
                        f.vel = ranged::turned(dir, off * d.special.spread_deg) * speed;
                        let fl = !on_floor || *fleet > 0.0;
                        self.air.push(Air {
                            f: f.clone(),
                            coal: None,
                            // (Draw and flight: the distance is added when it lands.)
                            share: l.draw + if fl { 10.0 } else { 0.0 },
                            kind: if l.full { Kind::FullShot } else { Kind::Shot },
                            hit: false,
                        });
                    }
                }
                self.air.retain_mut(|a| {
                    a.f.add_time(DT);
                    while a.f.due() {
                        if a.f.rect().intersects(&foe) {
                            let (draw, fl) = (a.share % 10.0, a.share >= 10.0);
                            let share =
                                ranged::damage_pct(d, draw, fl, 1.0, a.f.travelled, a.f.bounces);
                            blows.push((a.kind, share as f32 / 100.0, a.f.pos.x - a.f.vel.x));
                            return false;
                        }
                        if matches!(a.f.step(&solids), Step::Hit | Step::Spent) {
                            return false;
                        }
                    }
                    true
                });
            }
            Hands::Casts {
                d,
                tune,
                f,
                wisp,
                lit,
                knots,
                bite,
            } => {
                let light = match class {
                    WeaponClass::Spindle => !knots.is_empty(),
                    WeaponClass::Censer => !lit.is_empty(),
                    _ => wisp.is_some(),
                };
                let t = magic::Trigger {
                    pressed: input.attack_pressed
                        || (button && !was.attack_held && !was.attack_pressed),
                    held: button,
                    rapid: false,
                    free,
                    lit: light,
                };
                let hot = f.glow.damage_pct(&d.glow) as f32 / 100.0;
                let e = f.step(class, d, tune, t, DT);
                if e.cast {
                    if class == WeaponClass::Wisplamp {
                        *wisp = Some(Wisp::new(grip, aim, &d.focus, tune));
                    } else {
                        let speed = magic::throw_speed(class, &d.focus, 1.0);
                        let mut b = magic::Bolt::new(class, grip, aim * speed, 1.0).unwrap();
                        let bent = ranged::assist_in(
                            &b.f,
                            aim,
                            d.focus.assist_deg,
                            &target,
                            &solids,
                            AimAssist::Normal,
                        );
                        let dir = bent.map_or_else(
                            || ranged::turned(aim, -d.focus.loft_deg * aim.x.signum()),
                            |a| a.dir,
                        );
                        b.f.vel = dir * speed;
                        self.air.push(Air {
                            f: b.f.clone(),
                            coal: Some(b),
                            share: hot,
                            kind: Kind::Cast,
                            hit: false,
                        });
                    }
                }
                if e.recall
                    && let Some(w) = wisp
                {
                    w.home = true;
                }
                if e.guttered {
                    *wisp = None;
                }
                if let Some((strength, bright)) = e.special {
                    let r = kit().special(class).radius + 5.0;
                    let share = strength * if bright { 1.2 } else { 1.0 };
                    match class {
                        WeaponClass::Wisplamp => {
                            if let Some(w) = wisp.take()
                                && (w.pos - foe.center()).length() < r + 8.0
                            {
                                blows.push((Kind::Burst, share, w.pos.x));
                            }
                        }
                        WeaponClass::Spindle => {
                            let n = knots.len();
                            knots.clear();
                            blows.push((Kind::Burst, share * (0.6 + 0.2 * n as f32), self.pos.x));
                        }
                        _ => {
                            let under = lit.iter().find(|s| (s.pos.x - foe.center().x).abs() < r);
                            if let Some(s) = under {
                                blows.push((Kind::Burst, share, s.pos.x));
                            }
                            lit.clear();
                        }
                    }
                }
                if let Some(w) = wisp {
                    let steer = (input.x.abs() > 0.2 || input.up || input.down)
                        .then(|| ranged::keys_aim(input.x, input.up, input.down, false, facing));
                    let home = self.pos + V2::new(0.0, -16.0);
                    let solids: Vec<Rect> = solids.to_vec();
                    if !w.step(steer, home, &[foe.center()], &solids, &d.focus, tune, DT) {
                        *wisp = None;
                    } else if w.rect(&d.focus).intersects(&foe)
                        && !w.home
                        && w.strike(1, &d.focus, tune)
                    {
                        blows.push((Kind::Cast, hot, w.pos.x - w.vel.x));
                    }
                }
                knots.retain_mut(|k| {
                    *k -= DT;
                    *k > 0.0
                });
                lit.retain_mut(|s| {
                    s.left -= DT;
                    s.left > 0.0
                });
                *bite -= DT;
                let under = lit
                    .iter()
                    .filter(|s| s.rect(d.focus.light_radius).intersects(&foe))
                    .count();
                if under > 0 && *bite <= 0.0 {
                    *bite = d.focus.tick_secs;
                    let more = magic::stacked_pct(under as u8, &d.focus) as f32 / 100.0;
                    blows.push((Kind::Ground, more * hot, foe.center().x));
                }
                self.air.retain_mut(|a| {
                    let b = a.coal.as_mut().unwrap();
                    b.f.add_time(DT);
                    let mut keep = true;
                    while b.f.due() {
                        if !a.hit && b.f.rect().intersects(&foe) {
                            a.hit = true;
                            blows.push((Kind::Cast, a.share, b.f.pos.x - b.f.vel.x));
                            if class == WeaponClass::Spindle {
                                knots.push(d.focus.light_secs);
                                knots.truncate(usize::from(tune.lights));
                                keep = false;
                                break;
                            }
                            b.drop_down();
                        }
                        match b.step(&solids, &[]) {
                            BoltStep::Fly => {}
                            BoltStep::Rest(pos) => {
                                if lit.len() >= usize::from(tune.lights) {
                                    lit.remove(0);
                                }
                                lit.push(Smoulder {
                                    pos,
                                    left: d.focus.light_secs,
                                });
                                keep = false;
                                break;
                            }
                            _ => {
                                keep = false;
                                break;
                            }
                        }
                    }
                    a.f = b.f.clone();
                    keep
                });
            }
        }
        for (kind, share, from) in blows {
            self.strike(kind, share, from);
        }
    }

    /// The other's blows that arrive now. Returns whether one by hand was turned aside.
    fn meet(&mut self, them: &mut Fighter, stands: bool, hits: bool) {
        for b in &mut them.out {
            b.at -= 1;
        }
        let due: Vec<Blow> = {
            let (now, later) = std::mem::take(&mut them.out)
                .into_iter()
                .partition(|b| b.at == 0);
            them.out = later;
            now
        };
        for b in due {
            let stance = Stance {
                since_dash: self.since_dash,
                since_hurt: self.since_hurt,
                swing: self.c.swing_age().filter(|_| !self.c.ranged),
                facing: self.c.facing,
                x: self.pos.x,
            };
            let rules = DuelRules {
                hits,
                best_of: 1,
                even: true,
            };
            let safe = safe_secs(rules);
            match judge(&stance, b.kind, b.from, WINDOW, safe) {
                How::Taken => {
                    self.met[0] += 1;
                    let c = cost(rules, b.kind, b.weight, 1.0, false);
                    self.light = self.light.saturating_sub(c);
                    them.dealt += u32::from(c);
                    if !b.kind.small() {
                        self.since_hurt = 0.0;
                        let knock = weights::knock(Some(them.class), b.kind);
                        if !stands {
                            self.c
                                .duel_hurt(b.from, self.pos.x, &mut self.vel, knock, safe);
                            self.contacts.on_floor = false;
                        }
                    }
                }
                How::Dodged => self.met[1] += 1,
                How::Deflected => {
                    self.met[2] += 1;
                    if b.kind.by_hand() {
                        them.c.on_hit_landed(AttackDir::Side, &mut them.vel);
                    }
                }
                How::Nothing => {}
            }
        }
    }
}

/// One round: how long, and how much light either had left.
fn round(a: WeaponClass, b: WeaponClass, seed: u32, hits: bool) -> (f32, u16, u16, [u32; 3]) {
    let (mut x, mut y) = (
        Fighter::new(a, -64.0, seed * 2 + 1),
        Fighter::new(b, 64.0, seed.wrapping_mul(7919) + 3),
    );
    (x.hits, y.hits) = (hits, hits);
    let mut t = 0.0;
    while t < super::ROUND_SECS && x.light > 0 && y.light > 0 {
        t += DT;
        let (ix, iy) = (x.view(&y), y.view(&x));
        let (ix, iy) = (x.bot.step(&ix, DT), y.bot.step(&iy, DT));
        x.step(ix, &y);
        y.step(iy, &x);
        x.meet(&mut y, false, hits);
        y.meet(&mut x, false, hits);
    }
    let met = std::array::from_fn(|i| x.met[i] + y.met[i]);
    (t, x.light, y.light, met)
}

/// Points a second against somebody who stands there and takes it.
fn in_reach(class: WeaponClass) -> f32 {
    let far = match class {
        WeaponClass::Arbalest => 160.0,
        c if c.is_far() => 100.0,
        _ => 26.0,
    };
    let mut a = Fighter::new(class, -far / 2.0, 5);
    let mut b = Fighter::new(class, far / 2.0, 6);
    let secs = 30.0;
    for i in 0..(secs / DT) as u32 {
        let v = a.view(&b);
        // As fast as the hands allow, once the other can be hurt again.
        let mut input = MoveInput {
            aim: true,
            ..Default::default()
        };
        let open = b.since_hurt >= 0.45;
        match class {
            WeaponClass::Wisplamp => {
                input.attack_held = !(v.bright && a.pos.x < 0.0 && i % 7 == 0);
            }
            c if c.is_far() && v.draw.is_some() && !matches!(c, WeaponClass::Bow) => {
                input.attack_held = v.draw.is_some_and(|d| d < 1.0);
            }
            c if c.is_far() => {
                input.attack_pressed = v.ready && (open || c != WeaponClass::Bow);
                input.attack_held = !matches!(c, WeaponClass::Bow) && (v.lit > 1 || !c.is_magic());
            }
            _ => input.attack_pressed = v.ready && open,
        }
        a.pos.x = -far / 2.0;
        a.step(input, &b);
        b.since_hurt += DT;
        b.meet(&mut a, true, false);
        b.light = FULL;
    }
    a.dealt as f32 / secs
}

thread_local! {
    /// What [`tune`] tries in place of the table's numbers.
    static FACTORS: std::cell::RefCell<[f32; 14]> = const { std::cell::RefCell::new([1.0; 14]) };
}

/// Finds the factors with which every class wins about half its rounds and a round lasts 35 s.
#[test]
#[ignore = "for setting the table in weights.rs"]
fn tune() {
    for n in 0..24 {
        let (rows, short, long, _) = play_all();
        let secs = rows.iter().map(|r| r.secs).sum::<f32>() / rows.len() as f32;
        FACTORS.with_borrow_mut(|f| {
            for (f, r) in f.iter_mut().zip(&rows) {
                let step = 0.35 / (1.0 + n as f32 / 12.0);
                *f *= ((50.0 - r.won) / 50.0 * step).exp() * (secs / 35.0).powf(0.5);
                *f = f.clamp(0.5, 2.0);
            }
        });
        if n % 8 == 7 {
            println!("{secs:.0} s, {short:.0} to {long:.0}");
        }
    }
    let (rows, short, long, _) = play_all();
    println!("{short:.0} to {long:.0}");
    FACTORS.with_borrow(|f| {
        for (f, r) in f.iter().zip(&rows) {
            let (l, h) = weights::table(r.class);
            println!(
                "WeaponClass::{:?} => ({:.0}, {:.0}), // {:.0} % {:.0} s reach {:.1}",
                r.class,
                f32::from(l) * f,
                f32::from(h) * f,
                r.won,
                r.secs,
                r.reach / 10.0
            );
        }
    });
}

const N: u32 = 24;

struct Row {
    class: WeaponClass,
    reach: f32,
    secs: f32,
    won: f32,
    /// The same in rounds to hits, and how long those last.
    hits: (f32, f32),
}

fn point(a: u16, b: u16) -> f32 {
    match a.cmp(&b) {
        std::cmp::Ordering::Greater => 1.0,
        std::cmp::Ordering::Equal => 0.5,
        std::cmp::Ordering::Less => 0.0,
    }
}

fn play_all() -> (Vec<Row>, f32, f32, [u32; 3]) {
    let (mut short, mut long) = (f32::MAX, 0.0f32);
    let mut met = [0; 3];
    let rows = WeaponClass::ALL
        .into_iter()
        .map(|class| {
            let (mut secs, mut won, mut n) = (0.0, 0.0, 0.0);
            let mut hits = (0.0, 0.0);
            for other in WeaponClass::ALL {
                if other == class {
                    continue;
                }
                let mut pair = 0.0;
                for seed in 0..N {
                    let (t, a, b, m) = round(class, other, seed + 1, false);
                    (0..3).for_each(|i| met[i] += m[i]);
                    pair += t;
                    won += point(a, b);
                    let (t, a, b, _) = round(class, other, seed + 1, true);
                    hits = (hits.0 + point(a, b), hits.1 + t);
                    n += 1.0;
                }
                secs += pair;
                let mean = pair / N as f32;
                (short, long) = (short.min(mean), long.max(mean));
            }
            Row {
                class,
                reach: in_reach(class),
                secs: secs / n,
                won: won / n * 100.0,
                hits: (hits.0 / n * 100.0, hits.1 / n),
            }
        })
        .collect();
    (rows, short, long, met)
}

#[test]
fn all_classes_come_out_about_even() {
    let (rows, short, long, met) = play_all();
    println!(
        "| Weapon | Blow | Charged | Light a second in reach | Round | Rounds won | To 12 hits: a hit | round | won |"
    );
    println!("| --- | --- | --- | --- | --- | --- | --- | --- | --- |");
    for r in &rows {
        let (l, h) = weights::table(r.class);
        println!(
            "| {} | {:.1} | {:.1} | {:.1} | {:.0} s | {:.0} % | {} | {:.0} s | {:.0} % |",
            r.class.name(),
            f32::from(l) / 10.0,
            f32::from(h) / 10.0,
            r.reach / 10.0,
            r.secs,
            r.won,
            f32::from(weights::halves(Some(r.class))) / 2.0,
            r.hits.1,
            r.hits.0
        );
    }
    println!("rounds {short:.0} to {long:.0} s; taken, dodged, deflected {met:?}");
    for r in &rows {
        assert!(
            (30.0..=70.0).contains(&r.won),
            "{} wins {:.0} %",
            r.class.name(),
            r.won
        );
        assert!((15.0..=60.0).contains(&r.secs), "{}", r.class.name());
        let (won, secs) = r.hits;
        assert!(
            (20.0..=80.0).contains(&won) && (14.0..=60.0).contains(&secs),
            "{} to hits: {won:.0} % {secs:.0} s",
            r.class.name()
        );
    }
    assert!(short >= 12.0 && long <= 75.0, "{short} {long}");
    assert!(met[1] > 0 && met[2] > 0, "{met:?}");
}
