//! How the pilot answers a mini-boss (docs/MINIBOSSES.md): by the marks on the ground that show
//! every player where its blow will fall ([`Danger`]), whoever it is. It knows nothing else about
//! any of them: out of the marks before the blow, over what comes low, through what comes fast, and
//! back in when it stands open.

use super::super::enemy_ai::AttackId;
use super::super::enemy_ai::champion::Danger;
use super::super::math::V2;
use super::nav::Nav;
use super::{Foe, Keys, Order, Pilot, View};

/// Marks of one move the pilot takes in.
pub const MARKS: usize = 6;
/// Clear of a mark by this much (px).
const MARGIN: f32 = 6.0;
/// A box no higher than this over our feet is jumped.
const LOW: f32 = 34.0;
/// Seconds before the blow a dash or a jump goes off.
const LAST_MOMENT: f32 = 0.14;

/// The first few marks of `all`, as a [`Foe`] carries them.
pub fn marks(all: &[Danger]) -> [Option<Danger>; MARKS] {
    std::array::from_fn(|i| all.get(i).copied())
}

/// Where along the floor a mark hurts someone whose feet are at `me`: from, to, and whether it is
/// low enough to jump. `None`: not at this height.
fn span(d: &Danger, me: V2, tall: f32, half_w: f32) -> Option<(f32, f32, bool)> {
    let head = me.y - tall;
    match *d {
        Danger::Box(r) => (r.pos.y < me.y && r.pos.y + r.size.y > head).then(|| {
            let low = r.pos.y >= me.y - LOW;
            (r.pos.x, r.pos.x + r.size.x, low)
        }),
        Danger::Circle(c, r) => {
            let dy = (c.y - c.y.clamp(head, me.y)).abs();
            (dy < r).then(|| {
                let w = (r * r - dy * dy).sqrt();
                (c.x - w, c.x + w, false)
            })
        }
        Danger::Spot(p) => {
            let w = half_w + 10.0;
            ((p.y - me.y).abs() < 70.0).then_some((p.x - w, p.x + w, false))
        }
        // (What flies along a line is a shot, or a body: both are answered as they come.)
        Danger::Line(..) => None,
    }
}

impl Pilot {
    /// Keys against the move a mini-boss makes, if we chose to answer it (rolled once per move, with
    /// the better chance of a big plain telegraph). Default keys: stand and wait for it to be over.
    pub(super) fn mini_move(&mut self, v: &View, nav: &Nav, foes: &[Foe]) -> Option<Keys> {
        let Some(f) = foes.iter().find(|f| f.mini && (f.winding || f.attacking)) else {
            if foes.iter().any(|f| f.mini) {
                self.mini_judged = None;
                self.marks.clear();
            }
            return None;
        };
        let answer = match self.mini_judged {
            Some((id, att, a)) if id == f.id && att == f.attack => a,
            _ => {
                let a = self.dice.next() < (self.skill.dodge + 0.3).min(0.95);
                self.mini_judged = Some((f.id, f.attack, a));
                self.marks.clear();
                self.sprung = false;
                let (att, left) = (f.attack, f.mode_left);
                self.note(format!("mini move {att:?} left={left:.2} answer={a}"));
                a
            }
        };
        // Seen a reaction time ago, timed on what it does now (as a boss's).
        let f = v.foes.iter().find(|n| n.id == f.id)?;
        if !answer || !(f.winding || f.attacking) {
            return None;
        }
        if f.danger[0].is_some() {
            self.marks = f.danger.iter().flatten().copied().collect();
        }
        let left = if f.winding { f.mode_left } else { 0.0 };
        self.pass_body(v, f)
            .or_else(|| self.off_marks(v, nav, f, left))
    }

    /// `k` without the step, dash or turn in the air that would take us off the floor the fight is on
    /// ([`Order::floor_of`]), away from the foe.
    pub(super) fn mind_the_edge(&mut self, v: &View, nav: &Nav, o: &Order, mut k: Keys) -> Keys {
        let Some(at) = o.floor_of else {
            self.level = None;
            return k;
        };
        let y = match self.level {
            Some((p, y, _)) if p == at => y,
            _ => {
                let mut down = (0..160).map(|d| at.y + d as f32);
                let Some(y) = down.find(|y| nav.standing(V2::new(at.x, *y))) else {
                    return k;
                };
                self.level = Some((at, y, false));
                y
            }
        };
        let up = self.level.is_some_and(|l| l.2);
        let up = if v.on_floor {
            // (The kerb at its edge, too.)
            (y - 40.0..y + 6.0).contains(&v.feet.y)
        } else {
            up && v.feet.y < y + 6.0
        };
        self.level = Some((at, y, up));
        let dir = match (k.left, k.right) {
            (true, false) => -1.0,
            (false, true) => 1.0,
            // (With the feet planted the keys only aim.)
            _ if k.dash => f32::from(v.facing),
            _ => return k,
        };
        let foe = v.foes.iter().find(|f| f.mini && f.alive);
        if !up || k.aim || foe.is_none_or(|f| (f.center.x - v.feet.x) * dir > 0.0) {
            return k;
        }
        let floor = |d: f32| nav.standing(V2::new(v.feet.x + dir * d, y));
        k.dash &= floor(64.0) && floor(110.0);
        let coast = if v.on_floor {
            0.0
        } else {
            v.vel.x.abs() * 0.15
        };
        if !floor(14.0 + coast) {
            (k.left, k.right) = (false, false);
            if !v.on_floor && v.vel.x * dir > 0.0 {
                k.x(-dir);
            }
        }
        k
    }

    /// Carried over a mini-boss by the tide: down to it and down there, as a player who holds Down.
    /// (Afloat beside it Down is let go for the blow, which would go under us.)
    pub(super) fn dive(&mut self, v: &View, o: &Order, mut k: Keys) -> Keys {
        self.wet_t = if v.swimming { 4.0 } else { self.wet_t - v.dt };
        if o.floor_of.is_none() || v.ranged.is_some() || self.wet_t <= 0.0 || k.jump {
            return k;
        }
        let Some(f) = v.foes.iter().find(|f| f.mini && f.alive) else {
            return k;
        };
        if v.on_floor {
            k.down = true;
        } else if v.swimming {
            k.down = f.feet.y - v.feet.y > 24.0 || !k.attack;
        }
        k
    }

    /// A body that comes along the floor: through it with a dash, or over it.
    fn pass_body(&mut self, v: &View, f: &Foe) -> Option<Keys> {
        let line = self.marks.iter().find_map(|d| match d {
            Danger::Line(a, b) => Some((*a, *b)),
            _ => None,
        });
        let (a, b) = line?;
        let along = (b.y - a.y).abs() < 24.0 && a.y > v.feet.y - 40.0 && a.y < v.feet.y + 8.0;
        let bodily = matches!(f.attack, AttackId::Rush | AttackId::Own);
        if !(f.attacking && along && bodily) {
            return None;
        }
        let dx = f.center.x - v.feet.x;
        let gap = (dx.abs() - f.half_w).max(0.0);
        if f32::from(f.facing) * dx > 0.0 || gap > 170.0 {
            return None; // past us, or far off yet
        }
        let mut k = Keys::default();
        if gap < 36.0 && !self.sprung {
            self.sprung = true;
            k.x(dx.signum());
            k.dash = true;
            self.stats.dodges += 1;
        }
        self.mover.hop = None;
        Some(k)
    }

    /// Out of the marks, by the shorter way there is floor for: on foot, at the last moment over it
    /// or with a dash. Out of them already: no step back in before the blow is over.
    fn off_marks(&mut self, v: &View, nav: &Nav, f: &Foe, left: f32) -> Option<Keys> {
        let half = v.body.x.max(8.0) * 0.5 + MARGIN;
        let spans: Vec<_> = self
            .marks
            .iter()
            .filter_map(|d| span(d, v.feet, v.body.y.max(16.0), f.half_w))
            .map(|(a, b, low)| (a - half, b + half, low))
            .collect();
        let x = v.feet.x;
        let within = |x: f32| spans.iter().find(|(a, b, _)| (*a..=*b).contains(&x));
        let Some(&(.., low)) = within(x) else {
            let edge = |s: &(f32, f32, bool)| (s.0 - x).abs().min((s.1 - x).abs());
            let near = spans.iter().map(edge).fold(f32::MAX, f32::min);
            let gap = (f.center.x - x).abs() - f.half_w;
            // (From behind it one goes on striking.)
            return (near < 40.0 && gap > v.reach).then(Keys::default);
        };
        // The nearest place clear of them all.
        let clear = |dir: f32| {
            let steps = (1..=50).map(|i| i as f32 * 4.0);
            let mut out = steps.map(|d| (d, x + dir * d));
            let to = out.find(|(_, to)| within(*to).is_none())?;
            (!v.on_floor || nav.standing(V2::new(to.1, v.feet.y))).then_some((to.0, dir))
        };
        let ways = [clear(-1.0), clear(1.0)].into_iter().flatten();
        let best = ways.min_by(|a, b| a.0.total_cmp(&b.0));
        let mut k = Keys::default();
        self.mover.hop = None;
        if let Some((far, dir)) = best {
            k.x(dir);
            let late = far / self.params.run_speed.max(60.0) > left;
            if !late {
                return Some(k);
            }
            if !low && left < LAST_MOMENT && !self.sprung {
                self.sprung = true;
                k.dash = true;
                self.stats.dodges += 1;
                return Some(k);
            }
        }
        let rising = !v.on_floor && self.last.jump && v.vel.y < 0.0;
        let now = left < LAST_MOMENT && v.on_floor && !self.sprung && !self.last.jump;
        if rising || now {
            self.sprung = true;
            self.stats.dodges += u32::from(!rising);
            k.jump = true;
        }
        Some(k)
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::math::Rect;
    use super::super::super::movement::MoveParams;
    use super::super::super::zone::ZoneDef;
    use super::super::{Fight, Skill};
    use super::*;

    fn hall() -> Nav {
        let mut z = "zone t\nname T\nbiome ruins\nmap 0 0\ngrid\n".to_owned();
        let width = 40;
        z += &format!("{}\n", "#".repeat(width));
        for y in 0..8 {
            let p = if y == 7 { 'P' } else { '.' };
            z += &format!("#{p}{}#\n", ".".repeat(width - 3));
        }
        z += &format!("{}\nend\n", "#".repeat(width));
        Nav::new(&ZoneDef::parse(&z).unwrap(), MoveParams::default(), &[])
    }

    fn view(t: f32, foe: Foe) -> View {
        View {
            t,
            dt: 1.0 / 60.0,
            feet: V2::new(300.0, 144.0),
            on_floor: true,
            facing: 1,
            hp: 100,
            max_hp: 100,
            alive: true,
            reach: 30.0,
            body: V2::new(10.0, 26.0),
            foes: vec![foe],
            ..Default::default()
        }
    }

    fn champion(at: f32) -> Foe {
        Foe {
            id: 920,
            feet: V2::new(at, 144.0),
            center: V2::new(at, 124.0),
            half_w: 14.0,
            alive: true,
            aggro: true,
            mini: true,
            facing: -1,
            hp: 50,
            max_hp: 50,
            ..Default::default()
        }
    }

    /// The first keys it presses against `foe` held for a while (one that answers every move).
    fn answer(foe: Foe) -> Vec<Keys> {
        let skill = Skill {
            dodge: 1.0,
            ..Skill::COMPETENT
        };
        let mut nav = hall();
        let mut p = Pilot::new(skill, 7, MoveParams::default());
        // (0.95 at most: a seed that does.)
        let o = Order {
            fight: Fight::Only(vec![920]),
            ..Default::default()
        };
        let secs = foe.mode_left;
        (0..60)
            .map(|i| {
                let t = i as f32 / 60.0;
                let left = (secs - t).max(0.0);
                let now = Foe {
                    mode_left: left,
                    winding: foe.winding && left > 0.0,
                    attacking: foe.attacking || foe.winding && left <= 0.0,
                    ..foe
                };
                p.tick(&view(t, now), &mut nav, &o)
            })
            .collect()
    }

    #[test]
    fn it_walks_out_of_a_circle_it_has_time_for() {
        let foe = Foe {
            winding: true,
            mode_left: 0.8,
            attack: AttackId::Nova,
            danger: marks(&[Danger::Circle(V2::new(330.0, 124.0), 60.0)]),
            ..champion(330.0)
        };
        let k = answer(foe);
        assert!(k[..12].iter().all(|k| !k.dash), "before it could react");
        assert!(k[20..40].iter().all(|k| k.left), "stood in it");
        assert!(
            k.iter().any(|k| k.dash),
            "it never got out: a dash at the end"
        );
    }

    #[test]
    fn it_jumps_what_comes_low() {
        let foe = Foe {
            winding: true,
            mode_left: 0.6,
            attack: AttackId::Cleave,
            danger: marks(&[Danger::Box(Rect::new(150.0, 128.0, 170.0, 16.0))]),
            ..champion(330.0)
        };
        let k = answer(foe);
        let at = k.iter().position(|k| k.jump).expect("no jump");
        assert!((26..=40).contains(&at), "jumped at frame {at}");
    }

    #[test]
    fn it_dashes_through_a_rush() {
        let line = Danger::Line(V2::new(330.0, 138.0), V2::new(60.0, 138.0));
        let foe = Foe {
            attacking: true,
            attack: AttackId::Rush,
            danger: marks(&[line]),
            ..champion(340.0)
        };
        let k = answer(foe);
        let dash = k.iter().find(|k| k.dash).expect("no dash");
        assert!(dash.right, "through it");
    }

    #[test]
    fn it_does_not_back_off_the_floor_of_the_fight() {
        // A gallery five tiles up, its edge at x = 160.
        let mut z = "zone t\nname T\nbiome ruins\nmap 0 0\ngrid\n".to_owned();
        for row in [
            "########################",
            "#......................#",
            "#......................#",
            "#......................#",
            "#.........##############",
            "#......................#",
            "#......................#",
            "#......................#",
            "#P.....................#",
            "########################",
            "end",
        ] {
            z += row;
            z.push('\n');
        }
        let nav = Nav::new(&ZoneDef::parse(&z).unwrap(), MoveParams::default(), &[]);
        let mut p = Pilot::new(Skill::COMPETENT, 7, MoveParams::default());
        let foe = Foe {
            feet: V2::new(260.0, 64.0),
            center: V2::new(260.0, 44.0),
            ..champion(260.0)
        };
        let at = |x: f32, on_floor| View {
            feet: V2::new(x, 64.0),
            on_floor,
            ..view(0.0, foe)
        };
        let o = Order {
            floor_of: Some(V2::new(280.0, 64.0)),
            ..Default::default()
        };
        let mut keys = |x, on_floor, left, dash| {
            let k = Keys {
                left,
                right: !left,
                dash,
                ..Default::default()
            };
            p.mind_the_edge(&at(x, on_floor), &nav, &o, k)
        };
        assert!(keys(230.0, true, true, true).left, "room enough");
        let k = keys(200.0, true, true, true);
        assert!(k.left && !k.dash, "a dash would go over: {k:?}");
        assert!(!keys(164.0, true, true, false).left, "over the edge");
        assert!(!keys(164.0, false, true, false).left, "over it in the air");
        assert!(keys(164.0, true, false, true).right, "back to the foe");
    }

    #[test]
    fn it_does_not_step_back_into_the_marks() {
        let foe = Foe {
            winding: true,
            mode_left: 0.9,
            attack: AttackId::Cleave,
            danger: marks(&[Danger::Box(Rect::new(320.0, 90.0, 100.0, 54.0))]),
            ..champion(400.0)
        };
        let k = answer(foe);
        let back = k[25..50].iter().position(|k| k.right);
        assert_eq!(back, None, "stepped back in");
    }
}
