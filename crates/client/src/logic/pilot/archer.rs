//! The pilot with a ranged weapon (docs/RANGED.md): where a person stands with a bow, an
//! arbalest or a sling, when they draw, when they let go, and what they do when a foe is on them.
//!
//! Like the rest of the pilot it only presses keys and knows what a player sees: foes as they were
//! a reaction time ago, the walls on screen, its own quiver, and the arc a throw takes (the same
//! flight and the same aim assist the game shows as dots and a bracket). The assist's last word
//! is the game's, at the moment the shot leaves. Where to stand, getting away and looking for a
//! line are shared with the focuses ([`super::mage`]).

use super::super::access::AimAssist;
use super::super::enemy_ai::AttackId;
use super::super::magic;
use super::super::math::{Rect, V2};
use super::super::ranged::{self, Flight, Step, Target};
use super::super::stats::WeaponClass;
use super::nav::{Nav, spot_feet};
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
        // (Its bolts bite hardest at 150-180 px and fade beyond.)
        WeaponClass::Arbalest => (72.0, 135.0, 180.0, 270.0),
        // (A focus: inside the wisp's leash, a needle's flight, a coal's lob.)
        WeaponClass::Wisplamp => (50.0, 75.0, 145.0, 185.0),
        WeaponClass::Spindle => (50.0, 80.0, 140.0, 175.0),
        WeaponClass::Censer => (42.0, 65.0, 130.0, 160.0),
        _ => (56.0, 100.0, 200.0, 225.0),
    };
    Style { crowd, lo, hi, far }
}

/// On the perch, or in a jump from it.
pub fn perched(feet: V2, perch: V2) -> bool {
    (perch.x - feet.x).abs() < 28.0 && (-60.0..4.0).contains(&(feet.y - perch.y))
}

/// Keys that point the weapon.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Line {
    pub(super) x: f32,
    pub(super) up: bool,
    pub(super) down: bool,
    /// It gets there off a wall or the floor.
    bounces: u8,
}

impl Line {
    pub(super) fn point(self, k: &mut Keys) {
        k.x(self.x);
        k.up = self.up;
        k.down = self.down;
    }

    /// The keys of the one of eight ways nearest to `to`.
    pub(super) fn towards(to: V2) -> Self {
        let lean = 0.38 * to.length();
        Line {
            x: if to.x.abs() > lean {
                to.x.signum()
            } else {
                0.0
            },
            up: to.y < -lean,
            down: to.y > lean,
            bounces: 0,
        }
    }
}

/// What the archer has in mind.
#[derive(Debug, Clone, Default)]
pub(super) struct Archer {
    /// The foe it works on.
    pub(super) foe: Option<u32>,
    pub(super) look_t: f32,
    pub(super) line: Option<Line>,
    /// There would be a line from the top of a jump.
    pub(super) above: bool,
    /// Seconds with / without a line.
    pub(super) seen: f32,
    pub(super) blind: f32,
    /// Letting go waits for this long a look at the line (rolled per shot).
    pub(super) settle: f32,
    /// Draw at which it lets go (rolled per shot).
    pub(super) want: f32,
    /// The next stone is meant to skip (rolled per shot: every other one).
    pub(super) bank: bool,
    /// A shot being made with the bow: its keys, seconds left, pressed yet.
    pub(super) shot: Option<(Line, f32, bool)>,
    /// The bow's full draw is being held for.
    pub(super) fan: bool,
    /// Getting away: direction, seconds left.
    pub(super) flee: Option<(f32, f32)>,
    pub(super) flee_cd: f32,
    /// Seconds with a foe close by and no shot made: it is too quick to be got away from.
    pub(super) hounded: f32,
    pub(super) dash_cd: f32,
    /// Waiting for the quiver.
    pub(super) reload: bool,
    /// Pacing between shots: direction, seconds left.
    pub(super) pace: (f32, f32),
    pub(super) jump_cd: f32,
    /// Holding the draw on purpose (a dodge in between keeps the button down).
    pub(super) drawing: bool,
    /// Seconds left for the weapon to answer the press (keys act a moment later).
    pub(super) press_t: f32,
    /// Seconds jump stays down whatever happens (the feet leave the floor a moment later).
    pub(super) hop_t: f32,
    /// The place it goes to for a line (and where the foe was then), next look for one.
    pub(super) spot: Option<(V2, V2)>,
    pub(super) spot_t: f32,
    /// Trying elsewhere, since no place here will do: where to, seconds left.
    pub(super) roam: Option<(V2, f32)>,
    /// Looks in a row that found no place.
    pub(super) lost: u8,
    /// Jumps made from here for a line that wasn't there.
    pub(super) vain: u8,
    /// Standing places that looked good but had no line: (place, seconds left).
    pub(super) bad: Vec<(V2, f32)>,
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

pub(super) fn body(f: &Foe) -> Rect {
    let h = (f.feet.y - f.center.y).abs().max(5.0);
    Rect::new(
        f.center.x - f.half_w,
        f.center.y - h,
        f.half_w * 2.0,
        h * 2.0,
    )
}

/// What leaves the weapon from `pos` along `aim` (or a coal, or a needle), the assist's cone and
/// the lift of a level throw, both in degrees.
fn launched(
    class: WeaponClass,
    (draw, full): (f32, bool),
    pos: V2,
    aim: V2,
    reach: f32,
) -> Option<(Flight, f32, f32)> {
    if let Some(d) = magic::magic(class).map(|d| &d.focus) {
        let vel = aim * d.speed;
        let f = Flight::plain(class, pos, vel, d.gravity, d.radius, d.range * reach);
        return Some((f, d.assist_deg, d.loft_deg));
    }
    let d = ranged::ranged(class)?;
    let vel = aim * ranged::launch_speed(d, draw, full);
    Some((
        Flight::new(class, full, pos, vel, reach)?,
        d.assist_deg,
        d.loft_deg,
    ))
}

/// Does a shot at this draw, aimed with `l`'s keys from `feet`, get to foe `t`? (Bounces so far
/// when it does.) The same launch and bend as the game's (`nodes/game/ranged.rs`).
fn would_hit(
    class: WeaponClass,
    arms: &Arms,
    draw: (f32, bool),
    (feet, facing, on_floor): (V2, i8, bool),
    l: Line,
    t: &Foe,
    foes: &[Target],
) -> Option<u8> {
    let aim = ranged::keys_aim(l.x, l.up, l.down, on_floor, facing);
    let chest = feet + V2::new(0.0, -17.0);
    let (mut f, deg, loft) = launched(class, draw, chest, aim, arms.reach)?;
    let grip = feet + ranged::muzzle(aim, facing);
    f.pos = grip;
    if f.touches(&arms.walls) {
        f.pos = chest;
    }
    let dir = match ranged::assist_in(&f, aim, deg, foes, &arms.walls, AimAssist::Normal) {
        Some(a) => a.dir,
        None if aim.y.abs() < 0.1 => ranged::turned(aim, -loft * aim.x.signum()),
        None => aim,
    };
    let speed = f.vel.length();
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
        let step = f.step(&arms.walls);
        if class == WeaponClass::Censer && step == Step::Hit {
            // Down beside it, or under it: the fire gets there.
            let r = magic::magic(class)?.focus.light_radius * 0.7 + t.half_w;
            let near = (f.pos.x - t.center.x).abs() < r && (f.pos.y - t.feet.y).abs() < 14.0;
            return near.then_some(0);
        }
        if matches!(step, Step::Hit | Step::Spent) || f.bounces > 2 {
            return None;
        }
    }
    None
}

impl Pilot {
    /// The best keys to shoot `t` with from `feet`, if any.
    pub(super) fn find_line(
        &self,
        v: &View,
        feet: V2,
        on_floor: bool,
        t: &Foe,
        foes: &[Foe],
    ) -> Option<Line> {
        let (arms, class) = (v.arms.as_ref()?, v.shooter()?);
        let dx = t.center.x - feet.x;
        let far = self.style(class).far * arms.reach * self.range_k.clamp(0.85, 1.05);
        if (t.center - feet).length() - t.half_w > far {
            return None;
        }
        if class == WeaponClass::Wisplamp {
            // (A wisp is steered: seeing the foe is enough, or the corner to go round.)
            let chest = feet + V2::new(0.0, -17.0);
            return super::mage::way(chest, t, &arms.walls).map(|to| Line::towards(to - chest));
        }
        let power = match &v.ranged {
            Some(w) if ranged::ranged(class)?.draw_to_loose => {
                // At the draw it has, or the one it will let go at.
                let d = w.draw.unwrap_or(0.0).max(self.archer.want.min(1.0));
                (d, d >= 1.0)
            }
            _ => (1.0, false),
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
                class,
                &near,
                power,
                (feet, facing, on_floor),
                l,
                t,
                &targets,
            );
            if let Some(b) = hit {
                let l = Line { bounces: b, ..l };
                // Off the floor or a wall if that is what it is after, else straight; of two
                // alike the first (flattest) will do.
                let fits = |b: u8| (b > 0) == self.archer.bank;
                if best.is_none_or(|o| fits(b) && !fits(o.bounces)) {
                    best = Some(l);
                }
            }
        }
        best
    }

    /// The family's [`style`]; with [`Pilot::afar`], from as far off as its shots carry.
    pub(super) fn style(&self, c: WeaponClass) -> Style {
        let st = style(c);
        if !self.afar {
            return st;
        }
        Style {
            crowd: st.crowd * 1.5,
            lo: st.far * 0.8,
            hi: st.far * 0.95,
            far: st.far,
        }
    }

    /// Is there floor to walk on for `px` in direction `dir`?
    pub(super) fn room(nav: &Nav, feet: V2, dir: f32, px: f32) -> bool {
        let chest = feet - V2::new(0.0, 13.0);
        nav.clear(chest, chest + V2::new(dir * (px + 5.0), 0.0))
            && (1..=(px / 8.0).ceil() as i32)
                .all(|i| nav.standing(V2::new(feet.x + dir * 8.0 * i as f32, feet.y)))
    }

    /// Keeps a drawn weapon drawn through whatever else the hands do: letting go is a shot.
    pub(super) fn keep_draw(&self, v: &View, k: &mut Keys) {
        let held = v.ranged.as_ref().is_some_and(|w| {
            w.draw.is_some() && ranged::ranged(w.class).is_some_and(|d| d.draw_to_loose)
        });
        k.attack |= held && self.archer.drawing && self.last.attack;
        self.keep_lit(v, k);
    }

    /// [`Self::shoot`], from `perch` if the order names one (back up there after every dodge).
    pub(super) fn shoot_from(
        &mut self,
        v: &View,
        nav: &mut Nav,
        t: &Foe,
        foes: &[Foe],
        rooted: bool,
        perch: Option<V2>,
    ) -> Keys {
        let Some(p) = perch.filter(|_| !t.hidden) else {
            return self.shoot(v, nav, t, foes, rooted);
        };
        if perched(v.feet, p) {
            return self.shoot(v, nav, t, foes, true);
        }
        let mut k = self.go(v, nav, p, 10.0).0;
        self.keep_draw(v, &mut k);
        k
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
        if v.magic.is_some() {
            return self.cast(v, nav, t, foes, rooted);
        }
        let Some(w) = v.ranged else {
            return Keys::default();
        };
        let Some(def) = ranged::ranged(w.class) else {
            return Keys::default();
        };
        if self.archer.want <= 0.0 {
            self.plan_shot(w.class);
        }
        let st = self.style(w.class);
        // Drawn enough already: into its face, then away.
        let loaded = def.draw_to_loose && w.draw.is_some_and(|d| d >= 0.5);
        let mut k = match self.keep_off(v, nav, t, foes, rooted, st, loaded) {
            Ok(k) => k,
            Err(k) => return k,
        };
        let dx = t.center.x - v.feet.x;
        let gap = dx.abs() - t.half_w;
        let side = if dx < 0.0 { -1.0 } else { 1.0 };
        // An ability now and then, if one gets there from here.
        if let Some(c) = self.cast_from_afar(v, t, gap, side) {
            return c;
        }
        // Shoot the quiver empty, then let all of it come back: it does so in one go, and the
        // last of a full one hits hardest.
        if w.quiver == 0 {
            self.archer.reload = true;
        } else if w.quiver >= w.capacity {
            self.archer.reload = false;
        }
        self.look_for_line(v, nav, t, foes, &mut k);
        if w.class == WeaponClass::Bow {
            self.bow(v, nav, t, k, rooted)
        } else {
            self.draw_and_loose(v, nav, t, k, rooted)
        }
    }

    /// What every shooter does before it shoots: a new target looked at, sleepers woken, and
    /// room made when a foe is on it. `Err`: these keys are all for now. `loaded`: with a line, it
    /// would rather shoot than run.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn keep_off(
        &mut self,
        v: &View,
        nav: &mut Nav,
        t: &Foe,
        foes: &[Foe],
        rooted: bool,
        st: Style,
        loaded: bool,
    ) -> Result<Keys, Keys> {
        let mut k = Keys::default();
        let dt = v.dt.max(1e-4);
        if self.archer.foe != Some(t.id) {
            self.archer.foe = Some(t.id);
            self.archer.line = None;
            self.archer.look_t = 0.0;
            self.archer.blind = 0.0;
            self.archer.seen = 0.0;
            self.archer.bad.clear();
            self.archer.spot = None;
            self.archer.spot_t = 0.0;
        }
        self.archer.flee_cd -= dt;
        self.archer.dash_cd -= dt;
        self.archer.jump_cd -= dt;
        self.archer.hop_t -= dt;
        self.archer.pace.1 -= dt;
        for b in &mut self.archer.bad {
            b.1 -= dt;
        }
        self.archer.bad.retain(|b| b.1 > 0.0);
        // A hop on the way somewhere: finish it.
        if self.mover.hop.is_some() && !v.on_floor {
            return Err(self.go_continue(v, nav).0);
        }
        // Asleep or in hiding: go and wake it (shots pass a sleeping boss, and nobody shoots at
        // what looks like a lantern).
        if t.hidden {
            let c = t.center;
            let near = move |p: V2| (p.x - c.x).abs() <= 40.0 && (p.y - c.y).abs() <= 130.0;
            return Err(self.go_where(v, nav, t.feet, 40.0, &near, &near).0);
        }
        // Where the nearest one awake is: that decides about running.
        let gap_of = |f: &Foe| (f.center.x - v.feet.x).abs() - f.half_w;
        let close = foes
            .iter()
            .filter(|f| f.aggro && !f.untouchable && (f.center.y - (v.feet.y - 13.0)).abs() < 44.0)
            .min_by(|a, b| gap_of(a).total_cmp(&gap_of(b)))
            .copied()
            .unwrap_or(*t);
        let danger = (close.center.y - (v.feet.y - 13.0)).abs() < 44.0;
        let cside = if close.center.x < v.feet.x { -1.0 } else { 1.0 };
        let crowded =
            danger && close.aggro && gap_of(&close) < st.crowd * if t.boss { 1.25 } else { 1.0 };

        // Something small and quick that stays on us: enough running, a snap shot at it.
        if crowded {
            self.archer.hounded += dt;
        }
        let stand = self.archer.hounded > 1.6;
        // On the way out.
        if let Some((dir, left)) = self.archer.flee {
            self.archer.flee = (left > dt).then_some((dir, left - dt));
            // Into a wall, or past the edge of the floor: that's far enough.
            if v.on_floor && !Self::room(nav, v.feet, dir, 12.0) {
                self.archer.flee = None;
            } else {
                k.x(dir);
                self.keep_draw(v, &mut k);
                return Err(k);
            }
        }
        let shoots = loaded && self.archer.line.is_some();
        if crowded && !stand && !rooted && v.on_floor && self.archer.flee_cd <= 0.0 && !shoots {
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
            return Err(k);
        }
        Ok(k)
    }

    /// Whether there is a line to `t` from here, or from the top of a jump.
    pub(super) fn look_for_line(
        &mut self,
        v: &View,
        nav: &Nav,
        t: &Foe,
        foes: &[Foe],
        k: &mut Keys,
    ) {
        let dt = v.dt.max(1e-4);
        // Look for a line, as often as a person glances.
        self.archer.look_t -= dt;
        if self.archer.look_t <= 0.0 {
            self.archer.look_t = if v.on_floor { 0.1 } else { 0.05 };
            self.archer.line = self.find_line(v, v.feet, v.on_floor, t, foes);
            self.archer.above = self.archer.line.is_none()
                && v.on_floor
                && [30.0, 46.0].into_iter().any(|h| {
                    // (With a roof lower than that there is no such jump.)
                    let head = v.feet - V2::new(0.0, 24.0);
                    nav.clear(head, head - V2::new(0.0, h))
                        && self
                            .find_line(v, v.feet - V2::new(0.0, h), false, t, foes)
                            .is_some()
                });
        }
        if self.archer.line.is_some() {
            self.archer.seen += dt;
            self.archer.vain = 0;
            self.archer.blind = 0.0;
        } else {
            self.archer.seen = 0.0;
            self.archer.blind += dt;
        }
        // The top of a jump made to shoot: held to its full height.
        if self.last.jump && (self.archer.hop_t > 0.0 || !v.on_floor && v.vel.y < 0.0) {
            k.jump = true;
        }
    }

    /// Rolls how the next shot is made.
    pub(super) fn plan_shot(&mut self, class: WeaponClass) {
        self.archer.settle = self.dice.range(0.06, 0.22) + self.skill.reaction_jitter;
        self.archer.hounded = 0.0;
        self.archer.bank = class == WeaponClass::Sling && self.dice.next() < 0.5;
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

    pub(super) fn cast_from_afar(
        &mut self,
        v: &View,
        t: &Foe,
        gap: f32,
        side: f32,
    ) -> Option<Keys> {
        let arms = v.arms.as_ref()?;
        let n = usize::from(v.abilities).min(3);
        let busy = v.ranged.as_ref().is_some_and(|w| w.draw.is_some()) || self.mage.busy();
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
        let st = self.style(w.class);
        let dx = t.center.x - v.feet.x;
        let side = if dx < 0.0 { -1.0 } else { 1.0 };
        let gap = dx.abs() - t.half_w;
        // The Fantail: held until it is drawn, let go on the line.
        if self.archer.fan {
            let gone = self.archer.shot.is_none() && w.draw.is_none();
            if gone || self.archer.line.is_none() {
                self.archer.fan = false;
            } else if let (None, Some(l)) = (self.archer.shot, self.archer.line) {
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
        // (Nearly spent: a dash hands an arrow back; away if there is room, or in to a
        // better distance.)
        if w.quiver <= 1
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
                    self.archer.hop_t = 0.1;
                    k.jump = true;
                    return k;
                }
            }
            let wide = t.half_w >= 20.0 && gap < 110.0;
            self.archer.fan = w.quiver >= 4 && self.dice.next() < if wide { 0.45 } else { 0.15 };
            self.archer.shot = Some((l, 0.09, false));
            self.archer.hounded = 0.0;
            l.point(&mut k);
            return k;
        }
        self.pace(v, nav, gap, side, st, rooted, &mut k);
        k
    }

    /// Steps between shots: to the distance it likes, and never quite still.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn pace(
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
        let st = self.style(w.class);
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
                let hurry = self.archer.hounded > 1.6 || level && t.aggro && gap < st.crowd * 1.25;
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
        self.archer.press_t -= v.dt.max(1e-4);
        if self.archer.drawing && self.archer.press_t > 0.0 && self.last.attack {
            // Pressed: the draw begins any moment.
            if let Some(l) = self.archer.line {
                l.point(&mut k);
            }
            k.aim = v.on_floor;
            k.attack = true;
            return k;
        }
        self.archer.drawing = false;
        let ready = w.ready && w.quiver > 0 && !(self.archer.reload && gap > st.crowd);
        // A moment to draw in: nobody winding up at us close by.
        let safe = self.archer.hounded > 1.6
            || !(level
                && t.aggro
                && (gap < st.crowd
                    || (t.winding || t.attacking)
                        && gap < st.crowd + 40.0
                        && t.attack != AttackId::Throw));
        // Too far off to be sure of it: closer first.
        let hi = st.hi * v.arms.as_ref().map_or(1.0, |a| a.reach);
        if gap > hi * 1.1 && self.archer.line.is_some() && !rooted && v.on_floor {
            let there = (dx.abs() - hi).min(48.0);
            if Self::room(nav, v.feet, side, there) {
                k.x(side);
                return k;
            }
        }
        if ready && self.swing_t <= 0.0 && safe && (self.archer.line.is_some() || self.archer.above)
        {
            if let Some(l) = self.archer.line {
                l.point(&mut k);
            }
            k.aim = v.on_floor;
            k.attack = !self.last.attack;
            self.archer.drawing = k.attack;
            self.archer.press_t = 0.12;
            return k;
        }
        if !ready || self.swing_t > 0.0 {
            // Cranking: standing still is quicker, if it is far enough off.
            if self.archer.line.is_some() || !ready && self.archer.blind < 1.0 && gap < st.hi {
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
    pub(super) fn hop_up(&mut self, v: &View, rooted: bool, k: &mut Keys) -> bool {
        if rooted || !v.on_floor || self.last.jump || self.archer.jump_cd > 0.0 {
            return false;
        }
        self.archer.vain += 1;
        if self.archer.vain > 3 {
            // Three times nothing: not from here.
            self.archer.vain = 0;
            self.archer.above = false;
            self.archer.bad.push((v.feet, 6.0));
            self.archer.spot = None;
            return false;
        }
        self.archer.jump_cd = 0.9;
        self.archer.look_t = 0.12;
        self.archer.hop_t = 0.1;
        k.jump = true;
        true
    }

    /// No line: to a place that has one.
    pub(super) fn seek(
        &mut self,
        v: &View,
        nav: &mut Nav,
        t: &Foe,
        mut k: Keys,
        rooted: bool,
    ) -> Keys {
        if rooted || !v.on_floor {
            return k;
        }
        let Some(class) = v.shooter() else { return k };
        // (What leaves on the press can leave from the top of a jump.)
        let quick = match (&v.ranged, &v.magic) {
            (Some(w), _) => w.class == WeaponClass::Bow && w.quiver > 0,
            (_, Some(w)) => w.class != WeaponClass::Wisplamp && w.ready,
            _ => false,
        };
        if self.archer.above && quick && self.hop_up(v, rooted, &mut k) {
            return k;
        }
        let dx = t.center.x - v.feet.x;
        let (c, half) = (t.center, t.half_w);
        if t.shielded
            && (t.feet.y - v.feet.y).abs() < 30.0
            && !matches!(class, WeaponClass::Wisplamp | WeaponClass::Censer)
        {
            // A guard towards us: over it, and shoot it in the back.
            if dx.abs() < 46.0 {
                k.x(dx.signum());
                k.jump = !self.last.jump;
                return k;
            }
            let near = move |p: V2| (p.x - c.x).abs() <= 44.0 && (p.y - c.y).abs() <= 40.0;
            return self.go_where(v, nav, t.feet, 40.0, &near, &near).0;
        }
        let st = self.style(class);
        let reach = v.arms.as_ref().map_or(1.0, |a| a.reach);
        let bad: Vec<V2> = self.archer.bad.iter().map(|b| b.0).collect();
        // (The wisp is steered anywhere.)
        let deg = match magic::magic(class).map(|d| d.focus.assist_deg) {
            Some(d) if d > 0.0 => d * 0.8,
            Some(_) => 180.0,
            None => ranged::ranged(class).map_or(0.0, |d| d.assist_deg) * 0.8,
        };
        // (A coal only gets so high, with a little to spare to come down on it.)
        let lob = magic::magic(class)
            .map(|d| d.focus)
            .filter(|d| d.gravity > 0.0)
            .map(|d| d.speed * d.speed / d.gravity);
        let sight = nav.eyes();
        let good = move |p: V2, lo: f32, hi: f32| {
            let eye = p - V2::new(0.0, 15.0);
            let d = (c - eye).length() - half;
            let high = |l: f32| l / 2.0 - (c.x - eye.x).powi(2) / (2.0 * l) - 12.0;
            d >= lo
                && d <= hi
                && lob.is_none_or(|l| eye.y - c.y <= high(l))
                && on_an_aim(eye, c, deg)
                && !bad
                    .iter()
                    .any(|b| (b.x - p.x).abs() < 20.0 && (b.y - p.y).abs() < 60.0)
                && sight.clear(eye, c)
        };
        // (A lob falls short all at once, a flat shot only gets harder.)
        let far = st.far * reach * if lob.is_some() { 0.97 } else { 0.85 };
        let roof = nav.eyes();
        // Best the distance it likes; else anywhere with a line, from the top of a jump too.
        let like = |p: V2| good(p, st.lo * 0.8, st.hi * reach);
        let any = |p: V2| {
            good(p, 14.0, far)
                || [30.0, 44.0].iter().any(|h| {
                    let (up, head) = (V2::new(0.0, *h), p - V2::new(0.0, 24.0));
                    good(p - up, 14.0, far) && roof.clear(head, head - up)
                })
        };
        let dt = v.dt.max(1e-4);
        if let Some((p, left)) = self.archer.roam {
            let there = (p - v.feet).length() < 14.0;
            self.archer.roam = (left > dt && !there).then_some((p, left - dt));
            let (mk, _) = self.go(v, nav, p, 8.0);
            return Self::merge_move(k, mk);
        }
        self.archer.spot_t -= dt;
        if let Some((p, was)) = self.archer.spot {
            let there = (p.x - v.feet.x).abs() < 6.0 && (p.y - v.feet.y).abs() < 6.0;
            if there && self.archer.blind > 0.7 && self.archer.jump_cd < 0.3 {
                // Looked right, and yet nothing gets there from here.
                self.archer.bad.push((p, 6.0));
                self.archer.spot = None;
            } else if (was - c).length() > 32.0 || (!there && self.archer.spot_t < -2.0) {
                self.archer.spot = None;
            }
        }
        if self.archer.spot.is_none() && self.archer.spot_t <= 0.0 {
            self.archer.spot_t = 0.4;
            if let Some(cur) = nav.spot_at(v.feet) {
                let mut look = |ok: &dyn Fn(V2) -> bool| {
                    let plan = nav.plan(cur, &|s| ok(spot_feet(s)), c, 4_000)?;
                    Some(spot_feet(plan.last().map_or(cur, |e| e.to)))
                };
                let to = look(&like).or_else(|| look(&any));
                self.archer.lost = if to.is_some() {
                    0
                } else {
                    self.archer.lost + 1
                };
                if self.archer.lost > 3 {
                    // Nothing from here for a while: off to another floor, nearer to it if one
                    // is, and look again there.
                    self.archer.lost = 0;
                    let me = v.feet;
                    let away = |p: V2| (p - me).length() > 110.0;
                    let nearer = |p: V2| away(p) && (p - c).length() < (me - c).length() - 40.0;
                    let to = look(&nearer).or_else(|| look(&away));
                    self.archer.roam = to.map(|p| (p, 6.0));
                }
                self.archer.spot = to.map(|p| (p, c));
            }
        }
        if let Some((p, _)) = self.archer.spot {
            let (mk, _) = self.go(v, nav, p, 4.0);
            return Self::merge_move(k, mk);
        }
        // Nowhere (a flyer up under the roof): nearer, and wait for it.
        if dx.abs() > st.crowd && Self::room(nav, v.feet, dx.signum(), 16.0) {
            k.x(dx.signum());
        }
        k
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::super::{Order, Skill};
    use super::*;
    use crate::logic::movement::{Contacts, Controller, MoveInput, MoveParams};
    use crate::logic::pilot::Fight;
    use crate::logic::ranged::{Shooter, Trigger, Tune, keys_aim, ranged};
    use crate::logic::reach::Collider;
    use crate::logic::stats::{CombatProfile, base_stats};
    use crate::logic::zone::{TILE, ZoneDef};

    pub(in super::super) const DT: f32 = 1.0 / 60.0;

    /// `#` rows of a zone: a hall 60 wide, its floor at y = 192.
    pub(in super::super) fn hall(extra: &[(usize, usize, &str)]) -> ZoneDef {
        let mut rows = vec![format!("#{}#", ".".repeat(58)); 14];
        rows[0] = "#".repeat(60);
        for r in &mut rows[12..] {
            *r = "#".repeat(60);
        }
        rows[11].replace_range(2..3, "P");
        for (x, y, s) in extra {
            rows[*y].replace_range(*x..*x + s.len(), s);
        }
        let grid = rows.join("\n");
        ZoneDef::parse(&format!(
            "zone t\nname T\nbiome tide\nmap 0 0\ngrid\n{grid}\nend\n"
        ))
        .unwrap()
    }

    /// The zone's walls as the game hands them to the shots: one box per solid cell.
    pub(in super::super) fn walls(z: &ZoneDef) -> Vec<Rect> {
        let c = Collider::new(z);
        let mut out = Vec::new();
        for y in 0..z.height {
            for x in 0..z.width {
                let r = [x as f32, y as f32, x as f32 + 1.0, y as f32 + 1.0].map(|v| v * TILE);
                if c.hits_solid(r) {
                    out.push(Rect::new(r[0], r[1], TILE, TILE));
                }
            }
        }
        out
    }

    #[derive(Debug, Default)]
    struct Seen {
        /// (time, draw, full, distance to the foe) of every shot loosed.
        loosed: Vec<(f32, f32, bool, f32)>,
        hits: u32,
        shielded: u32,
        bounced: u32,
        /// (time, gap, feet, speed, quiver, draw) every frame.
        frames: Vec<(f32, f32, V2, f32, u8, Option<f32>)>,
        dashes: u32,
        jumps: u32,
        empty_presses: u32,
    }

    /// Plays the pilot with `class` against one foe that `foe(t, my feet)` moves, for `secs`.
    fn play(
        z: &ZoneDef,
        class: WeaponClass,
        from: V2,
        secs: f32,
        foe: impl Fn(f32, V2) -> Foe,
    ) -> Seen {
        let c = Collider::new(z);
        let walls = walls(z);
        let params = MoveParams::default();
        let mut nav = Nav::new(z, params, &[]);
        let mut p = Pilot::new(Skill::COMPETENT, 5, params);
        let mut ctl = Controller::new(params);
        ctl.ranged = true;
        let def = ranged(class).unwrap();
        let tune = Tune::new(
            class,
            &CombatProfile::new(&base_stats(), Some(class)),
            1.0,
            0.15,
        );
        let mut sh = Shooter::new(tune.capacity);
        let (mut feet, mut vel, mut facing) = (from, V2::ZERO, 1i8);
        let mut flights: Vec<Flight> = Vec::new();
        let (mut held, mut prev) = (Keys::default(), Keys::default());
        let mut out = Seen::default();
        let order = Order {
            fight: Fight::Around(10_000.0),
            ..Default::default()
        };
        for i in 0..(secs / DT) as u32 {
            let t = i as f32 * DT;
            let f = foe(t, feet);
            let on_floor = c.on_floor(feet.x, feet.y);
            let state = ranged_state(class, &sh);
            let v = View {
                t,
                dt: DT,
                feet,
                vel,
                on_floor,
                facing,
                hp: 100,
                max_hp: 100,
                alive: true,
                reach: 30.0,
                ranged: Some(state),
                arms: Some(Arms {
                    reach: 1.0,
                    walls: walls.clone(),
                    casts: [0.0; 3],
                }),
                foes: vec![f],
                ..Default::default()
            };
            let keys = p.tick(&v, &mut nav, &order);
            // Last frame's keys act this frame.
            let mut x = f32::from(i8::from(held.right) - i8::from(held.left));
            if x != 0.0 {
                facing = x as i8;
            }
            let aim = keys_aim(x, held.up, held.down, on_floor, facing);
            if held.aim && on_floor {
                x = 0.0;
            }
            let input = MoveInput {
                x,
                jump_pressed: held.jump && !prev.jump,
                jump_held: held.jump,
                dash_pressed: held.dash && !prev.dash,
                ..Default::default()
            };
            ctl.aim_speed = if state.draw.is_some() {
                def.draw_move_pct / 100.0
            } else {
                1.0
            };
            let contacts = Contacts {
                on_floor,
                wall: c.wall(feet.x, feet.y),
            };
            let (nv, ev) = ctl.step(DT, &input, contacts, vel);
            let (nx, ny, nv) = c.slide(feet.x, feet.y, nv * DT, nv);
            (feet, vel) = (V2::new(nx, ny), nv);
            let e = sh.step(
                def,
                &tune,
                Trigger {
                    pressed: held.attack && !prev.attack,
                    held: held.attack,
                    free: !ctl.is_dashing(),
                    dashed: ev.dashed,
                    still: on_floor && vel.x.abs() < 5.0,
                    ..Default::default()
                },
                DT,
            );
            out.dashes += u32::from(ev.dashed);
            out.jumps += u32::from(input.jump_pressed && on_floor);
            out.empty_presses += u32::from(e.empty);
            if let Some(l) = e.loose {
                let speed = crate::logic::ranged::launch_speed(def, l.draw, l.full);
                let grip = feet + crate::logic::ranged::muzzle(aim, facing);
                let mut s = Flight::new(class, l.full, grip, aim * speed, 1.0).unwrap();
                let target = Target {
                    id: f.id,
                    center: f.center,
                    vel: V2::ZERO,
                };
                let seen: &[Target] = if f.hidden { &[] } else { &[target] };
                let dir =
                    match crate::logic::ranged::assist(&s, aim, seen, &walls, AimAssist::Normal) {
                        Some(a) => a.dir,
                        None if aim.y.abs() < 0.1 => {
                            crate::logic::ranged::turned(aim, -def.loft_deg * aim.x.signum())
                        }
                        None => aim,
                    };
                s.vel = dir * speed;
                flights.push(s);
                out.loosed
                    .push((t, l.draw, l.full, (f.center - feet).length()));
            }
            flights.retain_mut(|s| {
                for _ in 0..4 {
                    if s.rect().intersects(&body(&f)) {
                        if f.shielded && s.vel.x.abs() > s.vel.y.abs() {
                            out.shielded += 1;
                        } else {
                            out.hits += 1;
                            out.bounced += u32::from(s.bounces > 0);
                        }
                        return false;
                    }
                    if matches!(s.step(&walls), Step::Hit | Step::Spent) {
                        return false;
                    }
                }
                true
            });
            out.frames.push((
                t,
                (f.center.x - feet.x).abs() - f.half_w,
                feet,
                vel.x.abs(),
                sh.quiver.cur,
                sh.draw(def),
            ));
            prev = held;
            held = keys;
            if std::env::var("SHOW").is_ok() && i % 12 == 0 {
                println!(
                    "{t:.1} gap {:.0} at {feet:?} draw {:?} q {} line {:?} above {} flee {:?} blind {:.1} seen {:.1} pt {:.2} sw {:.2} {keys:?}",
                    (f.center.x - feet.x).abs() - f.half_w,
                    sh.draw(def),
                    sh.quiver.cur,
                    p.archer.line,
                    p.archer.above,
                    p.archer.flee,
                    p.archer.blind,
                    p.archer.seen,
                    p.archer.press_t,
                    p.swing_t
                );
            }
        }
        out
    }

    fn ranged_state(class: WeaponClass, sh: &Shooter) -> crate::logic::ranged::Wielded {
        crate::logic::ranged::Wielded {
            class,
            quiver: sh.quiver.cur,
            capacity: sh.quiver.cap,
            draw: sh.draw(ranged(class).unwrap()),
            ready: sh.ready(),
        }
    }

    pub(in super::super) const FLOOR: f32 = 192.0;

    pub(in super::super) fn dummy(x: f32, y: f32) -> Foe {
        Foe {
            id: 1,
            feet: V2::new(x, y),
            center: V2::new(x, y - 10.0),
            half_w: 10.0,
            alive: true,
            aggro: true,
            facing: -1,
            // (Losing some all the time, or it would be given up.)
            hp: 1000,
            max_hp: 1000,
            ..Default::default()
        }
    }

    /// [`dummy`] with less HP every second.
    pub(in super::super) fn worn(t: f32, f: Foe) -> Foe {
        Foe {
            hp: 1000 - t as i32,
            ..f
        }
    }

    pub(in super::super) fn mean(v: impl Iterator<Item = f32>) -> f32 {
        let v: Vec<f32> = v.collect();
        v.iter().sum::<f32>() / v.len().max(1) as f32
    }

    #[test]
    fn each_family_stands_at_its_own_distance_and_hits() {
        let z = hall(&[]);
        for (class, lo, hi, least) in [
            (WeaponClass::Bow, 70.0, 160.0, 20),
            (WeaponClass::Arbalest, 130.0, 280.0, 6),
            (WeaponClass::Sling, 80.0, 220.0, 8),
        ] {
            let s = play(&z, class, V2::new(120.0, FLOOR), 20.0, |t, _| {
                worn(t, dummy(620.0, FLOOR))
            });
            let at = mean(s.frames.iter().filter(|f| f.0 > 6.0).map(|f| f.1));
            assert!((lo..hi).contains(&at), "{class:?} stands at {at:.0}");
            let shots = s.loosed.len() as u32;
            assert!(s.hits >= least, "{class:?}: {} hits of {shots}", s.hits);
            assert!(s.hits * 10 >= shots * 7, "{class:?}: {} of {shots}", s.hits);
        }
    }

    #[test]
    fn the_bow_keeps_moving_and_dashes_for_arrows() {
        let z = hall(&[]);
        let s = play(&z, WeaponClass::Bow, V2::new(480.0, FLOOR), 20.0, |t, _| {
            worn(t, dummy(620.0, FLOOR))
        });
        let moving = s.frames.iter().filter(|f| f.3 > 20.0).count();
        assert!(moving * 2 > s.frames.len(), "{moving} frames on the move");
        assert!(s.dashes >= 3, "{} dashes", s.dashes);
        assert!(s.jumps >= 3, "{} jumps", s.jumps);
        assert!(s.empty_presses <= 1, "{} clicks", s.empty_presses);
    }

    #[test]
    fn the_arbalest_plants_its_feet_and_draws_to_the_full() {
        let z = hall(&[]);
        let s = play(
            &z,
            WeaponClass::Arbalest,
            V2::new(420.0, FLOOR),
            20.0,
            |t, _| worn(t, dummy(620.0, FLOOR)),
        );
        let drawn: Vec<_> = s.frames.iter().filter(|f| f.5.is_some()).collect();
        let still = drawn.iter().filter(|f| f.3 < 10.0).count();
        assert!(still * 10 >= drawn.len() * 8, "{still} of {}", drawn.len());
        let full = s.loosed.iter().filter(|l| l.2).count();
        assert!(full * 3 >= s.loosed.len() * 2, "{:?}", s.loosed);
    }

    #[test]
    fn it_gets_away_from_a_foe_that_walks_up_to_it() {
        let z = hall(&[]);
        for class in WeaponClass::RANGED {
            // It walks at us, as fast as a roused one.
            let at = std::cell::Cell::new(700.0f32);
            let s = play(&z, class, V2::new(500.0, FLOOR), 20.0, |t, me| {
                let step = (me.x - at.get()).clamp(-70.0 * DT, 70.0 * DT);
                at.set(at.get() + step);
                worn(t, dummy(at.get(), FLOOR))
            });
            let touched = s.frames.iter().filter(|f| f.1 < 6.0).count() as f32 * DT;
            assert!(touched < 1.6, "{class:?}: touched for {touched:.1} s");
            assert!(s.hits >= 4, "{class:?}: {} hits", s.hits);
        }
    }

    #[test]
    fn a_quick_little_flyer_is_shot_not_run_from_forever() {
        let z = hall(&[]);
        for class in WeaponClass::RANGED {
            // It hangs about our head wherever we go, faster than we run.
            let at = std::cell::Cell::new(V2::new(560.0, 150.0));
            let s = play(&z, class, V2::new(500.0, FLOOR), 20.0, |t, me| {
                let to = me + V2::new(26.0 * (t * 1.7).sin(), -20.0) - at.get();
                let step = to.length().min(190.0 * DT);
                at.set(at.get() + to.normalized() * step);
                let f = worn(t, dummy(at.get().x, at.get().y));
                Foe {
                    center: at.get(),
                    feet: at.get() + V2::new(0.0, 5.0),
                    half_w: 5.0,
                    flyer: true,
                    ..f
                }
            });
            assert!(s.hits >= 3, "{class:?}: {} of {:?}", s.hits, s.loosed);
        }
    }

    #[test]
    fn a_foe_behind_a_wall_is_gone_round_and_one_on_a_ledge_is_hit_from_below() {
        // A wall three high between them.
        let wall: Vec<(usize, usize, &str)> = (9..12).map(|y| (24, y, "##")).collect();
        let z = hall(&wall);
        for class in WeaponClass::RANGED {
            let s = play(&z, class, V2::new(330.0, FLOOR), 25.0, |t, _| {
                worn(t, dummy(480.0, FLOOR))
            });
            assert!(s.hits >= 2, "{class:?}: {} of {:?}", s.hits, s.loosed);
        }
        // Up on a ledge 64 px high.
        let z = hall(&[(36, 8, "########")]);
        for class in WeaponClass::RANGED {
            let s = play(&z, class, V2::new(330.0, FLOOR), 25.0, |t, _| {
                worn(t, dummy(40.0 * TILE, 128.0))
            });
            assert!(s.hits >= 4, "{class:?}: {} of {:?}", s.hits, s.loosed);
        }
    }

    #[test]
    fn nothing_is_shot_at_a_lantern_or_a_sleeping_boss_until_it_wakes() {
        let z = hall(&[]);
        let hidden = |boss: bool| {
            play(
                &z,
                WeaponClass::Arbalest,
                V2::new(200.0, FLOOR),
                12.0,
                move |t, me| {
                    let woke = t > 1.0 && (me.x - 620.0).abs() < 60.0;
                    let f = worn(t, dummy(620.0, FLOOR));
                    Foe {
                        hidden: !woke,
                        boss,
                        aggro: woke,
                        ..f
                    }
                },
            )
        };
        for boss in [false, true] {
            let s = hidden(boss);
            let near = s.frames.iter().any(|f| f.1 < 60.0);
            assert!(near, "boss {boss}: went to wake it");
            assert!(
                s.loosed.iter().all(|l| l.3 < 130.0),
                "boss {boss}: {:?}",
                s.loosed
            );
        }
    }

    #[test]
    fn a_dodge_keeps_the_draw() {
        let z = hall(&[]);
        let mut nav = Nav::new(&z, MoveParams::default(), &[]);
        let skill = Skill {
            dodge: 1.0,
            ..Skill::COMPETENT
        };
        let mut p = Pilot::new(skill, 3, MoveParams::default());
        let class = WeaponClass::Arbalest;
        let mut dodged = false;
        for i in 0..240u32 {
            let t = i as f32 * DT;
            // A shot along the floor comes in at 1.4 s.
            let mut f = worn(t, dummy(500.0, FLOOR));
            f.ranged = true;
            f.winding = t > 1.0;
            f.center.x = 480.0;
            let v = View {
                t,
                dt: DT,
                feet: V2::new(320.0, FLOOR),
                on_floor: true,
                facing: 1,
                hp: 9,
                max_hp: 9,
                alive: true,
                ranged: Some(crate::logic::ranged::Wielded {
                    class,
                    quiver: 1,
                    capacity: 1,
                    draw: (p.last.attack).then_some(0.3),
                    ready: true,
                }),
                arms: Some(Arms {
                    reach: 1.0,
                    walls: Vec::new(),
                    casts: [0.0; 3],
                }),
                foes: vec![f],
                ..Default::default()
            };
            let was = p.last;
            let k = p.tick(
                &v,
                &mut nav,
                &Order {
                    fight: Fight::Around(1000.0),
                    ..Default::default()
                },
            );
            if k.jump && was.attack {
                dodged = true;
                assert!(k.attack, "the bolt flew off with the jump");
            }
        }
        assert!(dodged, "it jumps the shot");
    }
}
