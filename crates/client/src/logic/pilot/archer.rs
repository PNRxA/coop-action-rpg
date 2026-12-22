//! The pilot with a ranged weapon (docs/RANGED.md): where a person stands with a bow, an
//! arbalest or a sling, when they draw, when they let go, and what they do when a foe is on them.
//!
//! Like the rest of the pilot it only presses keys and knows what a player sees: foes as they were
//! a reaction time ago, the walls on screen, its own quiver, and the arc a throw takes (the same
//! flight and the same aim assist the game shows as dots and a bracket). The assist's last word
//! is the game's, at the moment the shot leaves.

use super::super::enemy_ai::AttackId;
use super::super::math::{Rect, V2};
use super::super::ranged::{self, Flight, Step, Target};
use super::super::stats::WeaponClass;
use super::nav::Nav;
use super::{Foe, Keys, Pilot, View};

/// What a player holding a ranged weapon knows besides the quiver.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Arms {
    /// Range multiplier of the weapon in hand.
    pub reach: f32,
    /// What stops a shot, around us (walls, closed gates).
    pub walls: Vec<Rect>,
    /// How far each ability on the bar gets (px; 0: it isn't an attack).
    pub casts: [f32; 3],
}

/// How a family is played: distances in px from us to the edge of the foe's body.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// Closer than this it gets away.
    pub crowd: f32,
    /// The distance it likes.
    pub lo: f32,
    pub hi: f32,
    /// The furthest it bothers to shoot from.
    pub far: f32,
}

pub fn style(c: WeaponClass) -> Style {
    let (crowd, lo, hi, far) = match c {
        WeaponClass::Bow => (52.0, 90.0, 130.0, 190.0),
        WeaponClass::Arbalest => (72.0, 150.0, 250.0, 380.0),
        _ => (56.0, 100.0, 200.0, 225.0),
    };
    Style { crowd, lo, hi, far }
}

/// Keys that point the weapon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Line {
    x: f32,
    up: bool,
    down: bool,
    /// It gets there off a wall or the floor.
    bounces: u8,
}

impl Line {
    fn point(self, k: &mut Keys) {
        k.x(self.x);
        k.up = self.up;
        k.down = self.down;
    }
}

/// What the archer has in mind.
#[derive(Debug, Clone, Default)]
pub(super) struct Archer {
    /// The foe it works on.
    foe: Option<u32>,
    look_t: f32,
    line: Option<Line>,
    /// There would be a line from the top of a jump.
    above: bool,
    /// Seconds with / without a line.
    seen: f32,
    blind: f32,
    /// Letting go waits for this long a look at the line (rolled per shot).
    settle: f32,
    /// Draw at which it lets go (rolled per shot).
    want: f32,
    /// A shot being made with the bow: its keys, seconds left, pressed yet.
    shot: Option<(Line, f32, bool)>,
    /// The bow's full draw is being held for.
    fan: bool,
    /// Getting away: direction, seconds left.
    flee: Option<(f32, f32)>,
    flee_cd: f32,
    dash_cd: f32,
    /// Waiting for the quiver.
    reload: bool,
    /// Pacing between shots: direction, seconds left.
    pace: (f32, f32),
    jump_cd: f32,
    /// Holding the draw on purpose (a dodge in between keeps the button down).
    pub(super) drawing: bool,
    /// Standing places that looked good but had no line: (place, seconds left).
    bad: Vec<(V2, f32)>,
}

/// The assist's cone by a rough look, for places not stood at yet: one of the eight ways points
/// from `from` to `to` within `deg`.
fn on_an_aim(from: V2, to: V2, deg: f32) -> bool {
    const D: f32 = std::f32::consts::FRAC_1_SQRT_2;
    let side = if to.x < from.x { -1.0 } else { 1.0 };
    let ways = [
        V2::new(side, 0.0),
        V2::new(side * D, -D),
        V2::new(side * D, D),
        V2::new(0.0, -1.0),
    ];
    ways.iter()
        .any(|w| ranged::angle_between(*w, to - from) <= deg)
}

fn body(f: &Foe) -> Rect {
    let h = (f.feet.y - f.center.y).abs().max(5.0);
    Rect::new(
        f.center.x - f.half_w,
        f.center.y - h,
        f.half_w * 2.0,
        h * 2.0,
    )
}

/// Does a shot at this draw, aimed with `l`'s keys from `feet`, get to foe `t`? (Bounces so far
/// when it does.) The same launch and bend as the game's (`nodes/game/ranged.rs`).
fn would_hit(
    class: WeaponClass,
    arms: &Arms,
    (draw, full): (f32, bool),
    (feet, facing, on_floor): (V2, i8, bool),
    l: Line,
    t: &Foe,
    foes: &[Target],
) -> Option<u8> {
    let def = ranged::ranged(class)?;
    let aim = ranged::keys_aim(l.x, l.up, l.down, on_floor, facing);
    let speed = ranged::launch_speed(def, draw, full);
    let chest = feet + V2::new(0.0, -17.0);
    let mut f = Flight::new(class, full, chest, aim * speed, arms.reach)?;
    let grip = feet + ranged::muzzle(aim, facing);
    f.pos = grip;
    if f.touches(&arms.walls) {
        f.pos = chest;
    }
    let dir = match ranged::assist(&f, aim, foes, &arms.walls) {
        Some(a) => a.dir,
        None if aim.y.abs() < 0.1 => ranged::turned(aim, -def.loft_deg * aim.x.signum()),
        None => aim,
    };
    f.vel = dir * speed;
    let target = body(t);
    // (A way that only gets there after a long roll isn't one a person sees.)
    let max = (1.6 / ranged::STEP) as u32;
    for i in 0..max {
        if i % 2 == 0 && f.rect().intersects(&target) {
            // A raised guard turns whatever comes in flat.
            let flat = f.vel.x.abs() > f.vel.y.abs();
            return (!(t.shielded && flat)).then_some(f.bounces);
        }
        if matches!(f.step(&arms.walls), Step::Hit | Step::Spent) || f.bounces > 2 {
            return None;
        }
    }
    None
}

impl Pilot {
    /// The best keys to shoot `t` with from `feet`, if any.
    fn find_line(&self, v: &View, feet: V2, on_floor: bool, t: &Foe, foes: &[Foe]) -> Option<Line> {
        let (arms, w) = (v.arms.as_ref()?, v.ranged.as_ref()?);
        let def = ranged::ranged(w.class)?;
        let dx = t.center.x - feet.x;
        let far = style(w.class).far * arms.reach * self.range_k.clamp(0.85, 1.05);
        if (t.center - feet).length() - t.half_w > far {
            return None;
        }
        let power = if def.draw_to_loose {
            // At the draw it has, or the one it will let go at.
            let d = w.draw.unwrap_or(0.0).max(self.archer.want.min(1.0));
            (d, d >= 1.0)
        } else {
            (1.0, false)
        };
        let m = 40.0;
        let (lo_x, hi_x) = (feet.x.min(t.center.x) - m, feet.x.max(t.center.x) + m);
        let near = Arms {
            walls: arms
                .walls
                .iter()
                .filter(|r| r.pos.x < hi_x && r.pos.x + r.size.x > lo_x)
                .copied()
                .collect(),
            ..arms.clone()
        };
        let targets: Vec<Target> = foes
            .iter()
            .filter(|f| !f.hidden && !f.untouchable)
            .map(|f| Target {
                id: f.id,
                center: f.center,
                vel: V2::ZERO,
            })
            .collect();
        let side = if dx < 0.0 { -1.0 } else { 1.0 };
        let mut best: Option<Line> = None;
        for (x, up, down) in [
            (side, false, false),
            (side, true, false),
            (side, false, true),
            (0.0, true, false),
            (0.0, false, true),
        ] {
            if x == 0.0 && dx.abs() > 60.0 {
                continue;
            }
            let l = Line {
                x,
                up,
                down,
                bounces: 0,
            };
            // (Straight up or down it shoots the way it already faces.)
            let facing = if x == 0.0 { v.facing } else { side as i8 };
            let hit = would_hit(
                w.class,
                &near,
                power,
                (feet, facing, on_floor),
                l,
                t,
                &targets,
            );
            if let Some(b) = hit {
                let l = Line { bounces: b, ..l };
                // A bounce is worth more; otherwise the first (flattest) will do.
                if best.is_none_or(|o| b.min(1) > o.bounces.min(1)) {
                    best = Some(l);
                }
            }
        }
        best
    }

    /// Is there floor to walk on for `px` in direction `dir`?
    fn room(nav: &Nav, feet: V2, dir: f32, px: f32) -> bool {
        (1..=(px / 8.0).ceil() as i32)
            .all(|i| nav.standing(V2::new(feet.x + dir * 8.0 * i as f32, feet.y)))
    }

    /// Keeps a drawn weapon drawn through whatever else the hands do: letting go is a shot.
    pub(super) fn keep_draw(&self, v: &View, k: &mut Keys) {
        let held = v.ranged.as_ref().is_some_and(|w| {
            w.draw.is_some() && ranged::ranged(w.class).is_some_and(|d| d.draw_to_loose)
        });
        k.attack |= held && self.archer.drawing && self.last.attack;
    }

    /// Fights `t` with the weapon in hand. `rooted`: a boss's move is being waited out, stay put.
    pub(super) fn shoot(
        &mut self,
        v: &View,
        nav: &mut Nav,
        t: &Foe,
        foes: &[Foe],
        rooted: bool,
    ) -> Keys {
        let mut k = Keys::default();
        let Some(w) = v.ranged else { return k };
        let Some(def) = ranged::ranged(w.class) else {
            return k;
        };
        let dt = v.dt.max(1e-4);
        let st = style(w.class);
        if self.archer.foe != Some(t.id) {
            self.archer.foe = Some(t.id);
            self.archer.line = None;
            self.archer.look_t = 0.0;
            self.archer.blind = 0.0;
            self.archer.seen = 0.0;
            self.archer.bad.clear();
        }
        self.archer.flee_cd -= dt;
        self.archer.dash_cd -= dt;
        self.archer.jump_cd -= dt;
        self.archer.pace.1 -= dt;
        for b in &mut self.archer.bad {
            b.1 -= dt;
        }
        self.archer.bad.retain(|b| b.1 > 0.0);
        if self.archer.want <= 0.0 {
            self.plan_shot(w.class);
        }
        // A hop on the way somewhere: finish it.
        if self.mover.hop.is_some() && !v.on_floor {
            return self.go_continue(v, nav).0;
        }
        // Asleep or in hiding: go and wake it (shots pass a sleeping boss, and nobody shoots at
        // what looks like a lantern).
        if (t.boss && !t.aggro) || t.hidden {
            let c = t.center;
            let near = move |p: V2| (p.x - c.x).abs() <= 40.0 && (p.y - c.y).abs() <= 130.0;
            return self.go_where(v, nav, t.feet, 40.0, &near, &near).0;
        }
        // Where the nearest one awake is: that decides about running.
        let gap_of = |f: &Foe| (f.center.x - v.feet.x).abs() - f.half_w;
        let close = foes
            .iter()
            .filter(|f| f.aggro && !f.untouchable && (f.center.y - (v.feet.y - 13.0)).abs() < 44.0)
            .min_by(|a, b| gap_of(a).total_cmp(&gap_of(b)))
            .copied()
            .unwrap_or(*t);
        let dx = t.center.x - v.feet.x;
        let gap = gap_of(t);
        let side = if dx < 0.0 { -1.0 } else { 1.0 };
        let danger = (close.center.y - (v.feet.y - 13.0)).abs() < 44.0;
        let cside = if close.center.x < v.feet.x { -1.0 } else { 1.0 };
        let crowded =
            danger && close.aggro && gap_of(&close) < st.crowd * if t.boss { 1.25 } else { 1.0 };

        // On the way out.
        if let Some((dir, left)) = self.archer.flee {
            self.archer.flee = (left > dt).then_some((dir, left - dt));
            // Into a wall, or past the edge of the floor: that's far enough.
            if v.on_floor && !Self::room(nav, v.feet, dir, 12.0) {
                self.archer.flee = None;
            } else {
                k.x(dir);
                self.keep_draw(v, &mut k);
                return k;
            }
        }
        if crowded && !rooted && v.on_floor && self.archer.flee_cd <= 0.0 {
            // Drawn enough already: into its face, then away.
            let loaded =
                def.draw_to_loose && w.draw.is_some_and(|d| d >= 0.5) && self.archer.line.is_some();
            if !loaded {
                let away = -cside;
                let dir = if Self::room(nav, v.feet, away, 64.0) {
                    away
                } else {
                    // Cornered: past it.
                    cside
                };
                let past = dir == cside;
                self.archer.flee = Some((dir, self.dice.range(0.3, 0.5) + f32::from(past) * 0.2));
                self.archer.flee_cd = self.dice.range(0.7, 1.1);
                self.archer.shot = None;
                self.archer.fan = false;
                k.x(dir);
                if self.archer.dash_cd <= 0.0 && !self.last.dash {
                    k.dash = true;
                    self.archer.dash_cd = self.dice.range(0.7, 1.2);
                    self.stats.dashes += 1;
                    // (A dash lets the string go anyway.)
                    self.archer.drawing = false;
                } else {
                    self.keep_draw(v, &mut k);
                }
                return k;
            }
        }
        // An ability now and then, if one gets there from here.
        if let Some(c) = self.cast_from_afar(v, t, gap, side) {
            return c;
        }
        // Look for a line, as often as a person glances.
        self.archer.look_t -= dt;
        if self.archer.look_t <= 0.0 {
            self.archer.look_t = if v.on_floor { 0.1 } else { 0.05 };
            self.archer.line = self.find_line(v, v.feet, v.on_floor, t, foes);
            self.archer.above = self.archer.line.is_none()
                && v.on_floor
                && [30.0, 46.0].into_iter().any(|h| {
                    self.find_line(v, v.feet - V2::new(0.0, h), false, t, foes)
                        .is_some()
                });
        }
        if self.archer.line.is_some() {
            self.archer.seen += dt;
            self.archer.blind = 0.0;
        } else {
            self.archer.seen = 0.0;
            self.archer.blind += dt;
        }
        // The top of a jump made to shoot: held to its full height.
        if !v.on_floor && self.last.jump && v.vel.y < 0.0 {
            k.jump = true;
        }
        if w.class == WeaponClass::Bow {
            self.bow(v, nav, t, k, rooted)
        } else {
            self.draw_and_loose(v, nav, t, k, rooted)
        }
    }

    /// Rolls how the next shot is made.
    fn plan_shot(&mut self, class: WeaponClass) {
        self.archer.settle = self.dice.range(0.06, 0.22) + self.skill.reaction_jitter;
        // Mostly the full draw (nothing lost by it but time); sometimes the finger is quicker.
        let r = self.dice.next();
        let patient = if class == WeaponClass::Arbalest {
            0.85
        } else {
            0.7
        };
        self.archer.want = if r < patient {
            1.0
        } else {
            self.dice.range(0.55, 0.9)
        };
    }

    fn cast_from_afar(&mut self, v: &View, t: &Foe, gap: f32, side: f32) -> Option<Keys> {
        let arms = v.arms.as_ref()?;
        let n = usize::from(v.abilities).min(3);
        let busy = v.ranged.as_ref().is_some_and(|w| w.draw.is_some());
        if n == 0 || self.cast_t > 0.0 || busy || self.archer.shot.is_some() {
            return None;
        }
        let level = (t.center.y - (v.feet.y - 13.0)).abs() < 26.0 + (t.feet.y - t.center.y).abs();
        let slot = (0..n)
            .map(|i| (self.cast_slot + i) % n)
            .find(|i| level && gap > 0.0 && gap < arms.casts[*i] * 0.9)?;
        let mut k = Keys::default();
        k.x(side);
        if f32::from(v.facing) != side {
            // Turn first.
            return Some(k);
        }
        self.cast_t = self.dice.range(1.8, 3.2);
        self.cast_slot = slot + 1;
        k.ability[slot] = true;
        self.stats.casts += 1;
        Some(k)
    }

    /// Bow: every press an arrow; steps and hops between them, a dash for more arrows.
    fn bow(&mut self, v: &View, nav: &mut Nav, t: &Foe, mut k: Keys, rooted: bool) -> Keys {
        let Some(w) = v.ranged else { return k };
        let dt = v.dt.max(1e-4);
        let st = style(w.class);
        let dx = t.center.x - v.feet.x;
        let side = if dx < 0.0 { -1.0 } else { 1.0 };
        let gap = dx.abs() - t.half_w;
        // The Fantail: held until it is drawn, let go on the line.
        if self.archer.fan {
            let gone = self.archer.shot.is_none() && w.draw.is_none();
            if gone || self.archer.line.is_none() {
                self.archer.fan = false;
            } else if self.archer.shot.is_none() {
                if let Some(l) = self.archer.line {
                    if w.draw == Some(1.0) {
                        l.point(&mut k);
                        k.aim = v.on_floor;
                        self.archer.fan = false;
                        self.stats.full += 1;
                        self.swing();
                        return k;
                    }
                    k.attack = true;
                    self.pace(v, nav, gap, side, st, rooted, &mut k);
                    return k;
                }
            }
        }
        // A shot under way: turn to it, press, let go.
        if let Some((l, left, pressed)) = self.archer.shot {
            l.point(&mut k);
            k.aim = v.on_floor && (l.up || l.down);
            k.attack = left <= 0.05;
            if k.attack && !pressed {
                self.stats.shots += 1;
                self.swing();
            }
            self.archer.shot = (left > dt).then_some((l, left - dt, k.attack));
            if self.archer.fan {
                k.attack |= self.archer.shot.is_none();
            }
            return k;
        }
        if w.quiver == 0 {
            self.archer.reload = true;
        } else if w.quiver >= 3.min(w.capacity) {
            self.archer.reload = false;
        }
        // Few arrows: a dash hands one back (away if there is room, or in to a better distance).
        if w.quiver <= 2
            && w.quiver < w.capacity
            && self.archer.dash_cd <= 0.0
            && v.on_floor
            && !rooted
            && !self.last.dash
        {
            let dir = if gap < st.hi { -side } else { side };
            let dir = [dir, -dir].into_iter().find(|d| {
                let to = gap - d * side * 48.0;
                Self::room(nav, v.feet, *d, 60.0) && to > st.crowd
            });
            if let Some(d) = dir {
                self.archer.dash_cd = self.dice.range(0.8, 1.6);
                self.stats.dashes += 1;
                k.x(d);
                k.dash = true;
                return k;
            }
        }
        let Some(l) = self.archer.line else {
            return self.seek(v, nav, t, k, rooted);
        };
        let ready = w.ready && w.quiver > 0 && !(self.archer.reload && gap > st.crowd);
        if ready && self.swing_t <= 0.0 && self.archer.seen >= self.archer.settle.min(0.15) {
            // Now and then off a hop (arrows bite harder from the air).
            if v.on_floor && !rooted && !self.last.jump && self.archer.jump_cd <= 0.0 {
                self.archer.jump_cd = self.dice.range(0.9, 2.4);
                if !l.up {
                    k.jump = true;
                    return k;
                }
            }
            let wide = t.half_w >= 20.0 && gap < 110.0;
            self.archer.fan = w.quiver >= 4 && self.dice.next() < if wide { 0.45 } else { 0.15 };
            self.archer.shot = Some((l, 0.09, false));
            l.point(&mut k);
            return k;
        }
        self.pace(v, nav, gap, side, st, rooted, &mut k);
        k
    }

    /// Steps between shots: to the distance it likes, and never quite still.
    #[allow(clippy::too_many_arguments)]
    fn pace(
        &mut self,
        v: &View,
        nav: &Nav,
        gap: f32,
        side: f32,
        st: Style,
        rooted: bool,
        k: &mut Keys,
    ) {
        if rooted || !v.on_floor {
            return;
        }
        if self.archer.pace.1 <= 0.0 {
            let dir = if gap < st.lo {
                -side
            } else if gap > st.hi {
                side
            } else if self.dice.next() < 0.5 {
                -side
            } else {
                side
            };
            self.archer.pace = (dir, self.dice.range(0.25, 0.6));
        }
        let dir = self.archer.pace.0;
        // (Not in towards it when it is near enough.)
        let in_close = dir == side && gap < st.lo;
        if !in_close && Self::room(nav, v.feet, dir, 16.0) {
            k.x(dir);
        }
    }

    /// Arbalest and sling: draw while it is safe, hold for the line, let go.
    fn draw_and_loose(
        &mut self,
        v: &View,
        nav: &mut Nav,
        t: &Foe,
        mut k: Keys,
        rooted: bool,
    ) -> Keys {
        let Some(w) = v.ranged else { return k };
        let st = style(w.class);
        let dx = t.center.x - v.feet.x;
        let side = if dx < 0.0 { -1.0 } else { 1.0 };
        let gap = dx.abs() - t.half_w;
        let level = (t.center.y - (v.feet.y - 13.0)).abs() < 60.0;
        let heavy = w.class == WeaponClass::Arbalest;
        if let Some(d) = w.draw {
            self.archer.drawing = true;
            k.attack = true;
            if let Some(l) = self.archer.line {
                // Coming at us: sooner rather than later.
                let hurry = level && t.aggro && gap < st.crowd * 1.25;
                let want = if hurry {
                    self.archer.want.min(0.5)
                } else {
                    self.archer.want
                };
                l.point(&mut k);
                k.aim = v.on_floor && (heavy || l.up || l.down || self.last.aim);
                if d >= want && (self.archer.seen >= self.archer.settle || hurry || !v.on_floor) {
                    k.attack = false;
                    k.aim = v.on_floor;
                    self.archer.drawing = false;
                    self.stats.shots += 1;
                    self.stats.full += u32::from(d >= 1.0);
                    self.swing();
                    self.plan_shot(w.class);
                } else if !heavy && v.on_floor && !k.aim {
                    // A sling winds up on the move.
                    k.left = false;
                    k.right = false;
                    self.pace(v, nav, gap, side, st, rooted, &mut k);
                }
                return k;
            }
            // Drawn, but no line from the ground: from a jump?
            if self.archer.above && d >= self.archer.want && self.hop_up(v, rooted, &mut k) {
                return k;
            }
            if self.archer.blind > 2.5 {
                // It won't come out: let it go and find a better place.
                k.attack = false;
                self.archer.drawing = false;
                self.stats.shots += 1;
                self.plan_shot(w.class);
                self.swing();
                return k;
            }
            // Sidle towards the liked distance with the draw held.
            if v.on_floor && self.archer.blind > 0.25 && !self.archer.above {
                let dir = if gap < st.lo { -side } else { side };
                if !rooted && gap > st.crowd && Self::room(nav, v.feet, dir, 16.0) {
                    k.x(dir);
                }
            }
            return k;
        }
        self.archer.drawing = false;
        let ready = w.ready && w.quiver > 0;
        // A moment to draw in: nobody winding up at us close by.
        let safe = !(level
            && t.aggro
            && (gap < st.crowd
                || (t.winding || t.attacking)
                    && gap < st.crowd + 40.0
                    && t.attack != AttackId::Throw));
        if ready && self.swing_t <= 0.0 && safe && (self.archer.line.is_some() || self.archer.above)
        {
            if let Some(l) = self.archer.line {
                l.point(&mut k);
            }
            k.aim = v.on_floor;
            k.attack = !self.last.attack;
            self.archer.drawing = k.attack;
            return k;
        }
        if !ready || self.swing_t > 0.0 {
            // Cranking: standing still is quicker, if it is far enough off.
            if self.archer.line.is_some() || !ready && self.archer.blind < 1.0 {
                let still = heavy && gap > st.lo * 0.7;
                if !still {
                    self.pace(v, nav, gap, side, st, rooted, &mut k);
                }
                return k;
            }
        }
        if self.archer.line.is_some() {
            self.pace(v, nav, gap, side, st, rooted, &mut k);
            return k;
        }
        self.seek(v, nav, t, k, rooted)
    }

    /// A jump to shoot from the top of. False: not now.
    fn hop_up(&mut self, v: &View, rooted: bool, k: &mut Keys) -> bool {
        if rooted || !v.on_floor || self.last.jump || self.archer.jump_cd > 0.0 {
            return false;
        }
        self.archer.jump_cd = 0.9;
        self.archer.look_t = 0.12;
        k.jump = true;
        true
    }

    /// No line: to a place that has one.
    fn seek(&mut self, v: &View, nav: &mut Nav, t: &Foe, mut k: Keys, rooted: bool) -> Keys {
        if rooted || !v.on_floor {
            return k;
        }
        let Some(w) = v.ranged else { return k };
        if self.archer.above
            && w.class == WeaponClass::Bow
            && w.quiver > 0
            && self.hop_up(v, rooted, &mut k)
        {
            return k;
        }
        let Some(def) = ranged::ranged(w.class) else {
            return k;
        };
        let dx = t.center.x - v.feet.x;
        let (c, half) = (t.center, t.half_w);
        if t.shielded && (t.feet.y - v.feet.y).abs() < 30.0 {
            // A guard towards us: over it, and shoot it in the back.
            if dx.abs() < 46.0 {
                k.x(dx.signum());
                k.jump = !self.last.jump;
                return k;
            }
            let near = move |p: V2| (p.x - c.x).abs() <= 44.0 && (p.y - c.y).abs() <= 40.0;
            return self.go_where(v, nav, t.feet, 40.0, &near, &near).0;
        }
        let st = style(w.class);
        let reach = v.arms.as_ref().map_or(1.0, |a| a.reach);
        let bad: Vec<V2> = self.archer.bad.iter().map(|b| b.0).collect();
        let deg = def.assist_deg * 0.8;
        let sight = nav.eyes();
        let good = move |p: V2, lo: f32, hi: f32| {
            let eye = p - V2::new(0.0, 15.0);
            let d = (c - eye).length() - half;
            d >= lo
                && d <= hi
                && on_an_aim(eye, c, deg)
                && !bad.iter().any(|b| (*b - p).length() < 20.0)
                && sight.clear(eye, c)
        };
        let key = V2::new((c.x / 24.0).round() * 24.0, (c.y / 24.0).round() * 24.0);
        let (lo, hi) = (st.lo * 0.8, st.hi * reach);
        if good(v.feet, st.crowd, st.far * reach * 0.85) && self.archer.blind > 0.7 {
            // Looked right, and yet nothing gets there from here.
            self.archer.bad.push((v.feet, 6.0));
            self.mover.target = None;
        }
        let like = |p: V2| good(p, lo, hi);
        let (mk, _) = self.go_where(v, nav, key, 24.0, &like, &like);
        if !self.mover.no_route {
            return Self::merge_move(k, mk);
        }
        // Nowhere at the distance it likes: anywhere it can shoot from (or be come at).
        self.mover.no_route = false;
        let any = |p: V2| good(p, 14.0, st.far * reach);
        let key = key + V2::new(0.0, 1000.0);
        let (mk, _) = self.go_where(v, nav, key, 24.0, &any, &any);
        if !self.mover.no_route {
            return Self::merge_move(k, mk);
        }
        if dx.abs() > st.crowd {
            k.x(dx.signum());
        }
        k
    }
}
