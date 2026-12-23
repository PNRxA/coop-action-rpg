//! The pilot with a focus (docs/MAGIC.md): it flies the wisp through foes and lets it burst in
//! the gold, stitches foes together and pulls the threads tight, lays coals where foes stand and
//! flares them up. Where it stands, how it gets away and finds a line is the archer's.
//!
//! It knows what the player sees: the glow meter, its own lights, the foes a reaction time ago.
//! It means to cash the glow in before the top; now and then it forgets (and the focus gutters).

use super::super::enemy_ai::footing::segment_hits;
use super::super::magic::{self, MAX_GLOW, Wielded};
use super::super::math::{Rect, V2};
use super::super::stats::WeaponClass;
use super::archer::{Line, Style, body};
use super::nav::Nav;
use super::{Foe, Keys, Pilot, View};

/// Glow it doesn't dare go beyond.
const EDGE: f32 = 95.0;
/// How often it isn't watching the meter.
const SLIP: f32 = 0.04;
/// Foes this near are fought together, px.
const GROUP: f32 = 165.0;

/// What the mage has in mind.
#[derive(Debug, Clone, Default)]
pub(super) struct Mage {
    /// Glow at which it cashes in (rolled each time; over 100: it isn't watching).
    pour: f32,
    /// The wisp is meant to be out; seconds left for the lamp to answer the press.
    out: bool,
    press_t: f32,
    /// The foe the wisp is steered at, and the keys that steer it until the next look.
    mark: Option<u32>,
    steer: Option<Line>,
    look_t: f32,
    /// A cast being made: its keys, seconds left, pressed yet.
    shot: Option<(Line, f32, bool)>,
    /// Holding on for the special, and for how long.
    hold: Option<f32>,
}

impl Mage {
    /// In the middle of a cast or a charge (an ability would spoil it).
    pub(super) fn busy(&self) -> bool {
        self.shot.is_some() || self.hold.is_some()
    }
}

/// Smoulders whose fire reaches `f`.
fn fires_under(w: &Wielded, f: &Foe, r: f32) -> usize {
    let b = body(f);
    w.smoulders
        .iter()
        .filter(|s| s.rect(r).intersects(&b))
        .count()
}

fn knots_on(w: &Wielded, id: u32) -> usize {
    w.knots.iter().filter(|k| k.foe == id).count()
}

/// Nearly dead, as far as its bar shows.
fn failing(f: &Foe, share: f32) -> bool {
    !f.boss && (f.hp as f32) < f.max_hp as f32 * share
}

/// The next point a wisp at `p` is steered to on its way to `f`, round one corner at most.
pub(super) fn way(p: V2, f: &Foe, walls: &[Rect]) -> Option<V2> {
    let c = f.center;
    let free = |a: V2, b: V2| !walls.iter().any(|w| segment_hits(a, b, 4.0, w));
    if free(p, c) || magic::sees(p, &body(f), walls) {
        return Some(c);
    }
    let out = f.half_w + 26.0;
    [
        V2::new(p.x, c.y - 16.0),
        V2::new(c.x - out, c.y - 16.0),
        V2::new(c.x + out, c.y - 16.0),
        V2::new(c.x, c.y - 48.0),
        V2::new(c.x, c.y + 40.0),
    ]
    .into_iter()
    .filter(|w| free(p, *w) && free(*w, c))
    .min_by(|a, b| {
        let len = |w: &V2| (*w - p).length() + (c - *w).length();
        len(a).total_cmp(&len(b))
    })
}

impl Pilot {
    /// Keeps what the held button keeps up (the wisp, a charge) through whatever else the hands
    /// do, short of the top.
    pub(super) fn keep_lit(&self, v: &View, k: &mut Keys) {
        let Some(w) = &v.magic else { return };
        let on = self.mage.out && (w.glow < EDGE || self.mage.pour > MAX_GLOW)
            || self.mage.hold.is_some();
        k.attack |= on && self.last.attack && !w.dark;
    }

    /// Rolls when the glow is cashed in next.
    fn plan_pour(&mut self, class: WeaponClass) {
        let (lo, hi) = match class {
            WeaponClass::Wisplamp => (80.0, 92.0),
            WeaponClass::Spindle => (80.0, 93.0),
            // (A coal is a big step: the last one that fits.)
            _ => (72.0, 86.0),
        };
        self.mage.pour = if self.dice.next() < SLIP {
            MAX_GLOW * 2.0
        } else {
            self.dice.range(lo, hi)
        };
    }

    /// Fights `t` with the focus in hand. `rooted`: a boss's move is being waited out, stay put.
    pub(super) fn cast(
        &mut self,
        v: &View,
        nav: &mut Nav,
        t: &Foe,
        foes: &[Foe],
        rooted: bool,
    ) -> Keys {
        let Some(w) = &v.magic else {
            return Keys::default();
        };
        if self.mage.pour <= 0.0 {
            self.plan_pour(w.class);
        }
        if w.dark {
            // Gone out: whatever was held is over.
            self.mage.out = false;
            self.mage.hold = None;
            self.mage.shot = None;
            self.plan_pour(w.class);
        }
        let st = self.style(w.class);
        let mut k = match self.keep_off(v, nav, t, foes, rooted, st, false) {
            Ok(k) => k,
            Err(k) => {
                // (Running with a wisp out drags it along; a cast not made yet is off.)
                self.mage.shot = None;
                return k;
            }
        };
        let dx = t.center.x - v.feet.x;
        let gap = dx.abs() - t.half_w;
        let side = if dx < 0.0 { -1.0 } else { 1.0 };
        // An ability now and then: it strikes out the light on a foe. It cools the focus, so
        // rather after a pour than on the way up, or to stay under the top; but not for ever.
        let cool = w.glow < 40.0 || w.glow > 88.0 || w.dark || self.cast_t < -2.0;
        if cool && let Some(mut c) = self.cast_from_afar(v, t, gap, side) {
            self.keep_lit(v, &mut c);
            return c;
        }
        self.look_for_line(v, nav, t, foes, &mut k);
        if w.class == WeaponClass::Wisplamp {
            self.fly_wisp(v, nav, t, foes, k, rooted, st)
        } else {
            self.throw(v, nav, t, foes, k, rooted, st)
        }
    }

    /// Wisplamp: hold and steer, let go in the gold with the wisp on the foe.
    #[allow(clippy::too_many_arguments)]
    fn fly_wisp(
        &mut self,
        v: &View,
        nav: &mut Nav,
        t: &Foe,
        foes: &[Foe],
        mut k: Keys,
        rooted: bool,
        st: Style,
    ) -> Keys {
        let Some(w) = &v.magic else { return k };
        let dt = v.dt.max(1e-4);
        let dx = t.center.x - v.feet.x;
        let side = if dx < 0.0 { -1.0 } else { 1.0 };
        let gap = dx.abs() - t.half_w;
        self.mage.press_t -= dt;
        if self.mage.out {
            k.attack = true;
            let Some(p) = w.wisp else {
                if self.mage.press_t > 0.0 || self.last.attack && !w.ready {
                    // Pressed: it leaves any moment (or a blow sent it home, and it comes again).
                    if let Some(l) = self.archer.line {
                        l.point(&mut k);
                    }
                    k.aim = v.on_floor;
                    return k;
                }
                self.mage.out = false;
                k.attack = false;
                return k;
            };
            // How far the light is from a body, by its nearest edge.
            let off = |f: &Foe| {
                let b = body(f);
                let to = V2::new(
                    p.x.clamp(b.pos.x, b.pos.x + b.size.x),
                    p.y.clamp(b.pos.y, b.pos.y + b.size.y),
                );
                (to - p).length()
            };
            let bright = w.glow >= w.bright_from;
            let caught = foes.iter().any(|f| !f.untouchable && off(f) < 26.0);
            let cash = w.glow >= self.mage.pour && caught
                || w.glow >= EDGE && self.mage.pour <= MAX_GLOW
                || bright && failing(t, 0.2) && off(t) < 26.0;
            // It can't get there from here (round a corner, too far): home with it.
            let lost = !bright && self.archer.blind > 1.5 && off(t) > 60.0;
            if cash || lost {
                k.attack = false;
                self.mage.out = false;
                self.stats.full += u32::from(cash);
                self.plan_pour(w.class);
                self.swing();
                return k;
            }
            // Several near each other: from one to the next, else through the same one again.
            let mark = self
                .mage
                .mark
                .and_then(|id| foes.iter().find(|f| f.id == id && !f.untouchable))
                .copied()
                .unwrap_or(*t);
            self.mage.look_t -= dt;
            if self.mage.look_t <= 0.0 {
                self.mage.look_t = self.dice.range(0.07, 0.13);
                let mark = if off(&mark) < 10.0 {
                    foes.iter()
                        .filter(|f| f.id != mark.id && f.aggro && !f.untouchable && !f.hidden)
                        .filter(|f| off(f) < 100.0 && (f.center - v.feet).length() < st.far)
                        .min_by(|a, b| off(a).total_cmp(&off(b)))
                        .copied()
                        .unwrap_or(*t)
                } else {
                    mark
                };
                self.mage.mark = Some(mark.id);
                // (On it, it turns about by itself.)
                let walls = v.arms.as_ref().map_or(&[][..], |a| &a.walls);
                self.mage.steer = (off(&mark) > 14.0)
                    .then(|| Line::towards(way(p, &mark, walls).unwrap_or(mark.center) - p));
            }
            if let Some(l) = self.mage.steer {
                l.point(&mut k);
                k.aim = v.on_floor;
            } else if gap < st.crowd * 1.3 || gap > st.hi * 1.2 {
                self.pace(v, nav, gap, side, st, rooted, &mut k);
            }
            return k;
        }
        if w.dark || !w.ready || self.swing_t > 0.0 {
            self.pace(v, nav, gap, side, st, rooted, &mut k);
            return k;
        }
        let Some(l) = self.archer.line else {
            return self.seek(v, nav, t, k, rooted);
        };
        if self.archer.seen < 0.12 || self.last.attack {
            return k;
        }
        l.point(&mut k);
        k.attack = true;
        self.mage.out = true;
        self.mage.press_t = 0.15;
        self.mage.mark = Some(t.id);
        self.mage.steer = Some(l);
        self.mage.look_t = 0.0;
        self.archer.hounded = 0.0;
        self.stats.shots += 1;
        k
    }

    /// Whether the special is worth it now, `soon`: with the cast about to be made.
    fn worth_pouring(&self, w: &Wielded, t: &Foe, foes: &[Foe], soon: bool) -> bool {
        let Some(d) = magic::magic(w.class).map(|d| &d.focus) else {
            return false;
        };
        let glow = w.glow + if soon { d.glow } else { 0.0 };
        let ripe = glow >= self.mage.pour;
        if w.class == WeaponClass::Spindle {
            let knots = usize::from(w.lights) + usize::from(soon);
            let fades = w.knots.iter().any(|k| k.left < 1.2);
            // Well tied and hot; or it finishes one off; or the thread is about to give.
            return ripe && knots >= 3
                || knots_on(w, t.id) + usize::from(soon) >= 2 && failing(t, 0.25)
                || !soon && fades && knots >= 3 && glow > 30.0;
        }
        // (A little wider than they burn: the flare is.)
        let r = d.light_radius + 4.0;
        let under = fires_under(w, t, r) + usize::from(soon);
        let caught = foes.iter().filter(|f| fires_under(w, f, r) > 0).count();
        ripe && (under >= 2 || caught >= 2)
            || glow >= w.bright_from && under >= 1 && failing(t, 0.25)
    }

    /// The next needle's way: a foe nearby that has no knot yet, else the one it fights.
    fn stitch(&self, v: &View, w: &Wielded, t: &Foe, foes: &[Foe]) -> Option<Line> {
        let free = |f: &&Foe| {
            f.id != t.id
                && f.aggro
                && !f.untouchable
                && !f.hidden
                && knots_on(w, f.id) == 0
                && (f.center - v.feet).length() < GROUP
        };
        let tied = magic::knotted(&w.knots).len();
        let other = (w.class == WeaponClass::Spindle && knots_on(w, t.id) > 0 && tied < 3)
            .then(|| foes.iter().filter(free))
            .into_iter()
            .flatten()
            .find_map(|f| self.find_line(v, v.feet, v.on_floor, f, foes));
        other.or(self.archer.line)
    }

    /// Spindle and censer: a press a cast, the last one before the top held on for the special.
    #[allow(clippy::too_many_arguments)]
    fn throw(
        &mut self,
        v: &View,
        nav: &mut Nav,
        t: &Foe,
        foes: &[Foe],
        mut k: Keys,
        rooted: bool,
        st: Style,
    ) -> Keys {
        let Some(w) = &v.magic else { return k };
        let dt = v.dt.max(1e-4);
        let dx = t.center.x - v.feet.x;
        let side = if dx < 0.0 { -1.0 } else { 1.0 };
        let gap = dx.abs() - t.half_w;
        // A cast under way: turn to it, press, let go (or hold on).
        if let Some((l, left, pressed)) = self.mage.shot {
            l.point(&mut k);
            k.aim = v.on_floor && (l.up || l.down);
            k.attack = left <= 0.05;
            if k.attack && !pressed {
                self.stats.shots += 1;
                self.swing();
                self.archer.hounded = 0.0;
            }
            self.mage.shot = (left > dt).then_some((l, left - dt, k.attack));
            return k;
        }
        let d = magic::magic(w.class).map_or(0.0, |d| d.focus.glow);
        // (Another one would put it out: let it cool, unless it isn't looking.)
        let safe = w.glow + d < EDGE + 2.0 || self.mage.pour > MAX_GLOW;
        if self.mage.hold.is_some() && !self.last.attack && w.ready && !safe {
            // A dodge made it let go: pressing again casts again, and that would be the end of it.
            self.mage.hold = None;
        }
        if let Some(held) = self.mage.hold {
            self.mage.hold = Some(held + dt);
            let nothing = w.lights == 0 && held > 0.5;
            let full = w.charge == Some(1.0);
            // The coals have to be down and the foe in them; not for ever.
            let r = magic::magic(w.class).map_or(0.0, |d| d.focus.light_radius) + 4.0;
            let lies = w.class == WeaponClass::Spindle
                || fires_under(w, t, r) >= usize::from(w.lights).clamp(1, 2) && held > 0.55;
            let now = full && (lies || held > 1.2);
            if now || nothing {
                self.stats.full += u32::from(now);
                self.mage.hold = None;
                self.plan_pour(w.class);
                self.swing();
                return k;
            }
            k.attack = true;
            self.step_about(v, nav, t, w, gap, side, st, rooted, &mut k);
            return k;
        }
        if w.dark {
            self.pace(v, nav, gap, side, st, rooted, &mut k);
            return k;
        }
        let level = (t.center.y - (v.feet.y - 13.0)).abs() < 60.0;
        let pressed = level && t.winding && gap < st.crowd && !t.ranged;
        // The thread is about to give, and nothing to stitch: pull.
        if self.archer.line.is_none()
            && self.worth_pouring(w, t, foes, false)
            && !self.last.attack
            && safe
        {
            k.attack = true;
            self.mage.hold = Some(0.0);
            return k;
        }
        if self.archer.line.is_none() {
            return self.seek(v, nav, t, k, rooted);
        }
        if w.ready
            && safe
            && !pressed
            && self.swing_t <= 0.0
            && !self.last.attack
            && self.archer.seen >= 0.1
            && let Some(l) = self.stitch(v, w, t, foes)
        {
            self.mage.hold = self.worth_pouring(w, t, foes, true).then_some(0.0);
            self.mage.shot = Some((l, 0.09, false));
            l.point(&mut k);
            return k;
        }
        self.step_about(v, nav, t, w, gap, side, st, rooted, &mut k);
        k
    }

    /// Steps between casts; with a fire burning, to where a walker has to come through it.
    #[allow(clippy::too_many_arguments)]
    fn step_about(
        &mut self,
        v: &View,
        nav: &Nav,
        t: &Foe,
        w: &Wielded,
        gap: f32,
        side: f32,
        st: Style,
        rooted: bool,
        k: &mut Keys,
    ) {
        let r = magic::magic(w.class).map_or(0.0, |d| d.focus.light_radius);
        let walker = !t.flyer && !t.boss && t.aggro;
        if walker && !rooted && v.on_floor && fires_under(w, t, r) == 0 {
            let fire = w
                .smoulders
                .iter()
                .filter(|s| (s.pos.y - v.feet.y).abs() < 20.0 && s.left > 1.0)
                .map(|s| s.pos.x)
                .find(|x| (x - v.feet.x).abs() < 100.0 && (t.center.x - x) * side > 0.0);
            if let Some(x) = fire {
                // The fire between us: a step behind it.
                let behind = (x - v.feet.x) * side;
                if behind < r + 14.0 && Self::room(nav, v.feet, -side, 16.0) {
                    k.x(-side);
                }
                return;
            }
        }
        self.pace(v, nav, gap, side, st, rooted, k);
    }
}

#[cfg(test)]
mod tests {
    use super::super::archer::tests::{DT, FLOOR, dummy, hall, mean, walls, worn};
    use super::super::{Arms, Fight, Order, Skill};
    use super::*;
    use crate::logic::magic::{
        Bolt, BoltStep, Focus, Knot, Smoulder, Trigger, Tune, Wisp, magic, stacked_pct,
    };
    use crate::logic::movement::{Contacts, Controller, MoveInput, MoveParams};
    use crate::logic::ranged::{self, Target, keys_aim};
    use crate::logic::reach::Collider;
    use crate::logic::stats::{CombatProfile, base_stats};
    use crate::logic::zone::ZoneDef;

    #[derive(Debug, Default)]
    struct Seen {
        casts: u32,
        /// Casts (or passes of the wisp) that struck, and the foes struck by an echo.
        hits: u32,
        /// (time, glow, foes caught, lights that had them) of every special.
        specials: Vec<(f32, f32, usize, usize)>,
        gutters: u32,
        /// (time, gap, speed, glow, foes standing in fire) every frame.
        frames: Vec<(f32, f32, f32, f32, usize)>,
        /// Most foes tied together at once.
        tied: usize,
        /// Bites of the fires, percent of one smoulder's.
        bites: i32,
    }

    /// Plays the pilot with `class` against the foes that `foes(t, my feet)` moves.
    fn play(
        z: &ZoneDef,
        class: WeaponClass,
        from: V2,
        secs: f32,
        foes: impl Fn(f32, V2) -> Vec<Foe>,
    ) -> Seen {
        let c = Collider::new(z);
        let walls = walls(z);
        let params = MoveParams::default();
        let mut nav = Nav::new(z, params, &[]);
        let mut p = Pilot::new(Skill::COMPETENT, 5, params);
        let mut ctl = Controller::new(params);
        ctl.ranged = true;
        let def = magic(class).unwrap();
        let fd = &def.focus;
        let prof = CombatProfile::new(&base_stats(), Some(class));
        let tune = Tune::new(class, &prof, 1.0, 0.15);
        let mut focus = Focus::default();
        let (mut feet, mut vel, mut facing) = (from, V2::ZERO, 1i8);
        let mut wisp: Option<Wisp> = None;
        let mut bolts: Vec<Bolt> = Vec::new();
        let mut knots: Vec<Knot> = Vec::new();
        let mut fires: Vec<Smoulder> = Vec::new();
        let mut bite_t = 0.0f32;
        let (mut held, mut prev) = (Keys::default(), Keys::default());
        let mut out = Seen::default();
        let order = Order {
            fight: Fight::Around(10_000.0),
            ..Default::default()
        };
        for i in 0..(secs / DT) as u32 {
            let t = i as f32 * DT;
            let around = foes(t, feet);
            let on_floor = c.on_floor(feet.x, feet.y);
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
                magic: Some(Wielded {
                    class,
                    glow: focus.glow.cur,
                    bright_from: def.glow.bright_from,
                    dark: focus.glow.out(),
                    charge: focus.charge(fd),
                    ready: focus.ready(),
                    lights: (knots.len() + fires.len()) as u8 + u8::from(wisp.is_some()),
                    capacity: tune.lights,
                    wisp: wisp.as_ref().filter(|w| !w.home).map(|w| w.pos),
                    knots: knots.clone(),
                    smoulders: fires.clone(),
                }),
                arms: Some(Arms {
                    reach: 1.0,
                    walls: walls.clone(),
                    casts: [0.0; 3],
                }),
                foes: around.clone(),
                ..Default::default()
            };
            let keys = p.tick(&v, &mut nav, &order);
            // Last frame's keys act this frame.
            let mut x = f32::from(i8::from(held.right) - i8::from(held.left));
            if x != 0.0 {
                facing = x as i8;
            }
            let aim = keys_aim(x, held.up, held.down, on_floor, facing);
            let steer = (x != 0.0 || held.up || held.down)
                .then(|| keys_aim(x, held.up, held.down, false, facing));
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
            let contacts = Contacts {
                on_floor,
                wall: c.wall(feet.x, feet.y),
            };
            let (nv, _) = ctl.step(DT, &input, contacts, vel);
            let (nx, ny, nv) = c.slide(feet.x, feet.y, nv * DT, nv);
            (feet, vel) = (V2::new(nx, ny), nv);
            let glow = focus.glow.cur;
            let e = focus.step(
                class,
                def,
                &tune,
                Trigger {
                    pressed: held.attack && !prev.attack,
                    held: held.attack,
                    rapid: false,
                    free: !ctl.is_dashing() || wisp.is_some(),
                    lit: !knots.is_empty() || !fires.is_empty() || wisp.is_some(),
                },
                DT,
            );
            out.casts += u32::from(e.cast);
            out.gutters += u32::from(e.guttered);
            let grip = feet + ranged::muzzle(aim, facing);
            if e.cast && class == WeaponClass::Wisplamp {
                wisp = Some(Wisp::new(grip, aim, fd, &tune));
            } else if e.cast {
                let mut b = Bolt::new(class, grip, aim * fd.speed, 1.0).unwrap();
                let targets: Vec<Target> = around
                    .iter()
                    .map(|f| Target {
                        id: f.id,
                        center: f.center,
                        vel: V2::ZERO,
                    })
                    .collect();
                let dir = match ranged::assist_in(
                    &b.f,
                    aim,
                    fd.assist_deg,
                    &targets,
                    &walls,
                    crate::logic::access::AimAssist::Normal,
                ) {
                    Some(a) => a.dir,
                    None if aim.y.abs() < 0.1 => ranged::turned(aim, -fd.loft_deg * aim.x.signum()),
                    None => aim,
                };
                b.f.vel = dir * fd.speed;
                bolts.push(b);
            }
            if e.recall
                && let Some(w) = &mut wisp
            {
                w.home = true;
            }
            if e.guttered {
                wisp = None;
            }
            if e.special.is_some() {
                let r = crate::logic::kit::kit().special(class).radius;
                let lights = |f: &Foe| match class {
                    WeaponClass::Spindle => knots.iter().filter(|k| k.foe == f.id).count(),
                    WeaponClass::Censer => fires
                        .iter()
                        .filter(|s| s.rect(r).intersects(&body(f)))
                        .count(),
                    _ => wisp
                        .iter()
                        .filter(|w| (w.pos - f.center).length() < r)
                        .count(),
                };
                let had: Vec<usize> = around.iter().map(lights).filter(|n| *n > 0).collect();
                out.specials.push((t, glow, had.len(), had.iter().sum()));
                knots.clear();
                fires.clear();
                wisp = None;
            }
            if let Some(w) = &mut wisp {
                let noses: Vec<V2> = around.iter().map(|f| f.center).collect();
                if !w.step(steer, grip, &noses, &walls, fd, &tune, DT) {
                    wisp = None;
                } else {
                    let r = w.rect(fd);
                    for f in around.iter().filter(|f| body(f).intersects(&r)) {
                        out.hits += u32::from(w.strike(f.id, fd, &tune));
                    }
                }
            }
            bolts.retain_mut(|b| {
                for _ in 0..4 {
                    let hit = around.iter().find(|f| b.f.rect().intersects(&body(f)));
                    if let Some(f) = hit.filter(|_| !b.falling) {
                        out.hits += 1;
                        if class == WeaponClass::Spindle {
                            crate::logic::magic::tie(&mut knots, f.id, tune.lights, fd.light_secs);
                            return false;
                        }
                        b.drop_down();
                    }
                    match b.step(&walls, &[]) {
                        BoltStep::Fly => {}
                        BoltStep::Rest(pos) => {
                            if fires.len() >= usize::from(tune.lights) {
                                fires.remove(0);
                            }
                            fires.push(Smoulder {
                                pos,
                                left: fd.light_secs,
                            });
                            return false;
                        }
                        _ => return false,
                    }
                }
                true
            });
            for k in &mut knots {
                k.left -= DT;
            }
            knots.retain(|k| k.left > 0.0);
            for s in &mut fires {
                s.left -= DT;
            }
            fires.retain(|s| s.left > 0.0);
            let under = |f: &Foe| {
                fires
                    .iter()
                    .filter(|s| s.bites(&body(f), fd.light_radius, &walls))
                    .count()
            };
            let burning = around.iter().filter(|f| under(f) > 0).count();
            bite_t -= DT;
            if bite_t <= 0.0 && burning > 0 {
                bite_t = fd.tick_secs;
                out.bites += around
                    .iter()
                    .map(under)
                    .filter(|n| *n > 0)
                    .map(|n| stacked_pct(n as u8, fd))
                    .sum::<i32>();
            }
            out.tied = out.tied.max(crate::logic::magic::knotted(&knots).len());
            let gap = around
                .iter()
                .map(|f| (f.center.x - feet.x).abs() - f.half_w)
                .fold(f32::MAX, f32::min);
            out.frames
                .push((t, gap, vel.x.abs(), focus.glow.cur, burning));
            if std::env::var("SHOW").is_ok() && i % 12 == 0 {
                println!(
                    "{t:.1} gap {gap:.0} at {feet:?} glow {:.0} knots {} fires {} wisp {:?} {:?} line {:?} {keys:?}",
                    focus.glow.cur,
                    knots.len(),
                    fires.len(),
                    wisp.as_ref().map(|w| w.pos),
                    p.mage,
                    p.archer.line,
                );
            }
            prev = held;
            held = keys;
        }
        if std::env::var("SHOW").is_ok() {
            println!(
                "{class:?}: casts {} hits {} specials {:?} gutters {} tied {} bites {}",
                out.casts, out.hits, out.specials, out.gutters, out.tied, out.bites
            );
        }
        out
    }

    fn bright_share(s: &Seen) -> f32 {
        s.frames.iter().filter(|f| f.3 >= 60.0).count() as f32 / s.frames.len() as f32
    }

    #[test]
    fn each_focus_keeps_its_distance_lands_and_pours_in_the_gold() {
        let z = hall(&[]);
        for (class, least) in [
            (WeaponClass::Wisplamp, 20),
            (WeaponClass::Spindle, 25),
            (WeaponClass::Censer, 14),
        ] {
            let s = play(&z, class, V2::new(120.0, FLOOR), 30.0, |t, _| {
                vec![worn(t, dummy(620.0, FLOOR))]
            });
            let at = mean(s.frames.iter().filter(|f| f.0 > 6.0).map(|f| f.1));
            assert!((60.0..170.0).contains(&at), "{class:?} stands at {at:.0}");
            assert!(s.hits >= least, "{class:?}: {} hits of {}", s.hits, s.casts);
            let n = s.specials.len();
            assert!((3..=9).contains(&n), "{class:?}: {:?}", s.specials);
            let good = |x: &&(f32, f32, usize, usize)| x.1 >= 60.0 && x.2 > 0;
            let ripe = s.specials.iter().filter(good).count();
            assert!(ripe * 4 >= n * 3, "{class:?}: {:?}", s.specials);
            assert!(s.gutters <= 1, "{class:?}: {} gutters", s.gutters);
            let b = bright_share(&s);
            assert!((0.12..0.7).contains(&b), "{class:?}: bright {b:.2}");
        }
    }

    #[test]
    fn the_spindle_ties_several_together_before_it_pulls() {
        let z = hall(&[]);
        let s = play(
            &z,
            WeaponClass::Spindle,
            V2::new(480.0, FLOOR),
            20.0,
            |t, _| {
                // (Of a row of them a needle only ever reaches the first.)
                [(1, 600.0, 0.0), (2, 380.0, 0.0), (3, 560.0, 72.0)]
                    .into_iter()
                    .map(|(id, x, up)| Foe {
                        id,
                        flyer: up > 0.0,
                        ..worn(t, dummy(x, FLOOR - up))
                    })
                    .collect()
            },
        );
        assert!(s.tied >= 2, "{} tied at most", s.tied);
        assert!(s.specials.iter().any(|p| p.2 >= 2), "{:?}", s.specials);
        assert!(s.specials.iter().all(|p| p.3 >= 2), "{:?}", s.specials);
    }

    #[test]
    fn the_censer_makes_walkers_come_through_the_fire() {
        let z = hall(&[]);
        let at = std::cell::Cell::new(700.0f32);
        let s = play(
            &z,
            WeaponClass::Censer,
            V2::new(500.0, FLOOR),
            25.0,
            |t, me| {
                let step = (me.x - at.get()).clamp(-55.0 * DT, 55.0 * DT);
                at.set(at.get() + step);
                vec![worn(t, dummy(at.get(), FLOOR))]
            },
        );
        let burning = s.frames.iter().filter(|f| f.4 > 0).count() as f32 / s.frames.len() as f32;
        assert!(burning > 0.35, "in the fire {burning:.2} of the time");
        assert!(s.bites > 1500, "{}", s.bites);
        assert!(s.specials.iter().any(|p| p.3 >= 2), "{:?}", s.specials);
    }

    #[test]
    fn it_gets_away_from_a_foe_that_walks_up_to_it() {
        let z = hall(&[]);
        for class in WeaponClass::MAGIC {
            let at = std::cell::Cell::new(700.0f32);
            let s = play(&z, class, V2::new(500.0, FLOOR), 20.0, |t, me| {
                let step = (me.x - at.get()).clamp(-70.0 * DT, 70.0 * DT);
                at.set(at.get() + step);
                vec![worn(t, dummy(at.get(), FLOOR))]
            });
            let touched = s.frames.iter().filter(|f| f.1 < 6.0).count() as f32 * DT;
            assert!(touched < 1.6, "{class:?}: touched for {touched:.1} s");
            assert!(s.hits >= 6, "{class:?}: {} hits", s.hits);
        }
    }

    #[test]
    fn a_wisp_is_steered_onto_a_flyer_and_a_ledge() {
        let z = hall(&[(36, 8, "########")]);
        let low = hall(&[(36, 9, "########")]);
        for class in WeaponClass::MAGIC {
            // (A coal isn't thrown as high as a needle flies.)
            let (z, y) = match class {
                WeaponClass::Censer => (&low, 144.0),
                _ => (&z, 128.0),
            };
            let s = play(z, class, V2::new(330.0, FLOOR), 25.0, |t, _| {
                vec![worn(t, dummy(640.0, y))]
            });
            assert!(s.hits >= 4, "{class:?}: {} of {}", s.hits, s.casts);
        }
        let s = play(
            &z,
            WeaponClass::Wisplamp,
            V2::new(330.0, FLOOR),
            20.0,
            |t, _| {
                let c = V2::new(400.0 + 60.0 * (t * 1.3).sin(), 110.0);
                vec![Foe {
                    center: c,
                    feet: c + V2::new(0.0, 5.0),
                    half_w: 6.0,
                    flyer: true,
                    ..worn(t, dummy(c.x, c.y))
                }]
            },
        );
        assert!(s.hits >= 10, "{} hits", s.hits);
    }

    #[test]
    fn a_dodge_keeps_the_wisp_out() {
        let z = hall(&[]);
        let mut nav = Nav::new(&z, MoveParams::default(), &[]);
        let skill = Skill {
            dodge: 1.0,
            ..Skill::COMPETENT
        };
        let mut p = Pilot::new(skill, 3, MoveParams::default());
        let mut dodged = false;
        for i in 0..240u32 {
            let t = i as f32 * DT;
            // A shot along the floor comes in at 1.4 s.
            let mut f = worn(t, dummy(460.0, FLOOR));
            f.ranged = true;
            f.winding = t > 1.0;
            let v = View {
                t,
                dt: DT,
                feet: V2::new(320.0, FLOOR),
                on_floor: true,
                facing: 1,
                hp: 9,
                max_hp: 9,
                alive: true,
                magic: Some(Wielded {
                    class: WeaponClass::Wisplamp,
                    glow: 30.0,
                    bright_from: 60.0,
                    dark: false,
                    charge: None,
                    ready: !p.last.attack,
                    lights: 0,
                    capacity: 1,
                    wisp: p.last.attack.then_some(V2::new(440.0, 180.0)),
                    knots: Vec::new(),
                    smoulders: Vec::new(),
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
            let order = Order {
                fight: Fight::Around(1000.0),
                ..Default::default()
            };
            let k = p.tick(&v, &mut nav, &order);
            if (k.jump || k.dash) && was.attack {
                dodged = true;
                assert!(k.attack, "the wisp went home with the jump");
            }
        }
        assert!(dodged, "it jumps the shot");
    }
}
