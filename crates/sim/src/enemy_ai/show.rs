//! A foe on show (the bestiary's stage): a brain that nobody fights, put through its states one after
//! the other. What it looks like comes from the same functions as in play ([`EnemyBrain::sprite_anim`],
//! [`pose::clip`]) and its wind-ups last as long as in play, so the book can't tell of a pose that no fight
//! has. Nothing here runs in a zone.

use super::defs::RareWay;
use super::pose::Clip;
use super::{Archetype, AttackId, EnemyBrain, EnemyDef, Mode, boss, champion, pose, rare};
use crate::math::V2;

/// Every attack a kind telegraphs.
pub fn attacks(def: &EnemyDef) -> Vec<AttackId> {
    use AttackId as A;
    match def.archetype {
        Archetype::Crawler => vec![A::Lunge],
        Archetype::Flyer => vec![A::Dive],
        Archetype::Turret => vec![A::Spit],
        Archetype::Brute => vec![A::Charge],
        Archetype::Dropper => vec![A::Drop, A::Pounce],
        Archetype::Guard => vec![A::Bash],
        Archetype::Burrower => vec![A::Erupt],
        Archetype::Lobber => vec![A::Lob],
        Archetype::Swarm => vec![A::Dart],
        Archetype::Skimmer => vec![A::Rake],
        Archetype::Grappler => vec![A::Hook, A::Bite],
        Archetype::Warden => vec![A::Shove],
        Archetype::Summoner => vec![A::Conjure, A::Hush],
        Archetype::Ambusher => vec![A::Snap],
        Archetype::Roller => vec![A::Roll],
        Archetype::Pulser => vec![A::Toll],
        Archetype::Jetter => vec![A::InkSpit, A::Jet],
        Archetype::Duelist if def.ai.lamp != 0 => vec![A::Sweep, A::Overhead, A::Throw],
        Archetype::Duelist => vec![A::Sweep, A::Overhead],
        Archetype::Mender => vec![A::Chant, A::Puff],
        Archetype::Leaper => vec![A::Bound],
        Archetype::Sniper => vec![A::Glint],
        Archetype::Blinker if def.ai.lamp != 0 => vec![A::Step, A::Reave, A::Throw],
        Archetype::Blinker => vec![A::Step, A::Reave],
        Archetype::Bearer => vec![A::Stoop],
        Archetype::Crusher => vec![A::Press],
        Archetype::Splicer => vec![A::Splice],
        Archetype::Drifter => vec![A::Tumble],
        Archetype::Douser => vec![A::Cap, A::Snuff],
        Archetype::Shroud => vec![A::Billow],
        Archetype::Rebounder => vec![A::Run],
        Archetype::Bristler => vec![A::Jab, A::Pins],
        Archetype::Chimer => vec![A::Strike, A::Shoulder],
        Archetype::Champion => def
            .ai
            .mini
            .iter()
            .flat_map(|m| &m.moves)
            .map(|m| super::champion::attack_id(m.pattern))
            .collect(),
        Archetype::Rare => match way(def) {
            Some(RareWay::Flee) => Vec::new(),
            Some(RareWay::Hide) => vec![A::Bite],
            _ => vec![A::Call],
        },
        // (Its hands and its head have blows of their own: `crate::giant`.)
        Archetype::Part => vec![],
        Archetype::Boss => {
            let mut v: Vec<A> = Vec::new();
            for n in def.ai.boss.patterns.iter().flatten() {
                let a = A::from_name(n);
                assert_ne!(a, A::None, "{}: unknown attack {n}", def.key);
                if !v.contains(&a) {
                    v.push(a);
                }
            }
            v
        }
    }
}

/// How long the wind-up of `attack` is, in a usual world (bosses: in `phase`).
pub fn windup_secs(def: &'static EnemyDef, attack: AttackId, phase: u8) -> f32 {
    use AttackId as A;
    let ai = &def.ai;
    match (def.archetype, attack) {
        (Archetype::Dropper, A::Drop) => ai.drop_windup,
        (_, A::Bite) if def.is_rare() => rare::BITE_WINDUP,
        (_, A::Call) => rare::CALL_WINDUP,
        (_, A::Bite | A::Hush | A::Puff | A::Jet) => ai.bite_windup,
        (Archetype::Douser, A::Cap) => ai.cap_windup,
        (Archetype::Bristler, A::Pins) => ai.swell_windup,
        (Archetype::Chimer, A::Shoulder) => ai.over_windup,
        (Archetype::Duelist, A::Overhead) => ai.over_windup,
        (Archetype::Duelist | Archetype::Blinker, A::Throw) => ai.throw_windup,
        (Archetype::Blinker, A::Step) => ai.step_windup,
        (Archetype::Champion, _) => own_move(def, attack).map_or(0.6, |(_, m)| m.windup),
        (Archetype::Boss, _) => {
            let b = brain(def, phase);
            let sp = boss::phase_speed(&b);
            match ai.boss.style.as_str() {
                "wraith" => super::wraith::windup_for(&b, attack, sp),
                "sough" => super::sough::windup_for(&b, attack, sp),
                "beacon" => super::beacon::windup_for(&b, attack),
                "keeper" => super::keeper::windup_for(&b, attack),
                "scales" => super::scales::windup_for(&b, attack),
                _ => boss::windup_for(&b, attack),
            }
        }
        _ => ai.windup,
    }
}

/// The attacks of a boss in `phase` (everybody else has one phase: all of theirs).
pub fn attacks_in(def: &EnemyDef, phase: u8) -> Vec<AttackId> {
    let mut v = attacks(def);
    if let Some(p) = def.ai.boss.patterns.get(usize::from(phase.max(1)) - 1)
        && def.is_boss()
    {
        v.retain(|a| p.iter().any(|n| n == a.name()));
    }
    v
}

/// How many phases a foe's fight has.
pub fn phases(def: &EnemyDef) -> u8 {
    if def.is_boss() {
        def.ai.boss.patterns.len().max(1) as u8
    } else {
        1
    }
}

fn own_move(def: &EnemyDef, attack: AttackId) -> Option<(usize, &super::defs::MoveDef)> {
    let moves = &def.ai.mini.as_ref()?.moves;
    let mut all = moves.iter().enumerate();
    all.find(|(_, m)| champion::attack_id(m.pattern) == attack)
}

fn brain(def: &'static EnemyDef, phase: u8) -> EnemyBrain {
    let mut b = EnemyBrain::new(def, V2::ZERO, 1);
    b.has_ceiling = def.archetype == Archetype::Dropper;
    b.phase = match def.archetype {
        Archetype::Boss => phase.max(1),
        // (Awake.)
        Archetype::Champion => 1,
        _ => 0,
    };
    b
}

/// What it is asked to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// As it is met before anything happens: asleep, in disguise, shut.
    Rest,
    Stand,
    Walk,
    Blow(AttackId),
    /// It goes down.
    Fall,
}

/// A stretch of a show: a state, and for how long.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Beat {
    mode: Mode,
    secs: f32,
}

/// A foe going through one of its acts, over and over.
pub struct Show {
    pub b: EnemyBrain,
    act: Act,
    beats: Vec<Beat>,
    at: usize,
}

impl Show {
    pub fn new(def: &'static EnemyDef, phase: u8, act: Act) -> Self {
        let mut me = Self {
            b: brain(def, phase),
            act,
            beats: Vec::new(),
            at: 0,
        };
        me.beats = me.script();
        me.enter(0);
        me
    }

    /// Everything there is to see of it, in the order of the pages.
    pub fn acts(def: &EnemyDef, phase: u8) -> Vec<Act> {
        if def.is_part() {
            return vec![Act::Stand, Act::Fall];
        }
        let mut v = vec![Act::Stand];
        // (Only the sheets that have a row for it.)
        let style = def.ai.boss.style.as_str();
        let rests = match def.archetype {
            Archetype::Champion => true,
            Archetype::Boss => {
                phase <= 1 && matches!(style, "sough" | "beacon" | "scales" | "keeper")
            }
            Archetype::Rare => way(def) == Some(RareWay::Hide),
            _ => false,
        };
        if rests {
            v.insert(0, Act::Rest);
        }
        if walks(def) {
            v.push(Act::Walk);
        }
        v.extend(attacks_in(def, phase).into_iter().map(Act::Blow));
        v.push(Act::Fall);
        v
    }

    fn script(&self) -> Vec<Beat> {
        let def = self.b.def;
        let beat = |mode, secs: f32| Beat { mode, secs };
        let n = match self.act {
            Act::Rest | Act::Stand | Act::Walk => return vec![beat(Mode::Idle, 60.0)],
            Act::Fall => return vec![beat(Mode::Idle, 1.0), beat(Mode::Attack, 2.4)],
            Act::Blow(n) => n,
        };
        let ai = &def.ai;
        let wait = beat(Mode::Chase, 0.9);
        let tell = beat(Mode::Windup, windup_secs(def, n, self.b.phase));
        let live = beat(Mode::Attack, self.live(n));
        let after = |secs: f32| beat(Mode::Recover, secs.max(0.4));
        match def.archetype {
            // Hangs, drops, and goes back up; on the floor it pounces.
            Archetype::Dropper if n == AttackId::Drop => vec![
                beat(Mode::Idle, 1.1),
                tell,
                beat(Mode::Fall, 0.4),
                beat(Mode::Prowl, 0.9),
            ],
            Archetype::Dropper => vec![beat(Mode::Prowl, 0.8), tell, live],
            Archetype::Burrower => vec![
                beat(Mode::Idle, 1.0),
                tell,
                live,
                after(ai.exposed_time),
                beat(Mode::Burrow, ai.dive_time_burrow),
            ],
            // It runs until something stops it, and that is the time to strike.
            Archetype::Brute | Archetype::Roller | Archetype::Rebounder => {
                vec![wait, tell, live, beat(Mode::Stunned, ai.stun_time)]
            }
            Archetype::Rare if way(def) == Some(RareWay::Hide) => {
                vec![beat(Mode::Idle, 1.4), tell, live, after(rare::AFTER_BITE)]
            }
            Archetype::Rare | Archetype::Crawler | Archetype::Turret => vec![wait, tell, live],
            // Furniture first.
            Archetype::Shroud => vec![beat(Mode::Idle, 1.2), tell, live, after(ai.recover_time)],
            // Bald, until they have grown again.
            Archetype::Bristler if n == AttackId::Pins => {
                vec![wait, tell, live, after(ai.exposed_time)]
            }
            // It hangs in its own sheet for a while.
            Archetype::Boss if n == AttackId::Cover => {
                vec![wait, tell, live, after(ai.boss.tangled_time)]
            }
            Archetype::Ambusher => vec![beat(Mode::Idle, 1.2), tell, live, after(ai.recover_time)],
            Archetype::Champion => {
                let rest = own_move(def, n).map_or(1.0, |(_, m)| m.recover);
                vec![wait, tell, live, after(rest)]
            }
            Archetype::Boss => vec![wait, tell, live, after(ai.boss.recover_time)],
            // (A step leads straight into the cut; shown by itself it simply ends.)
            _ => vec![wait, tell, live, after(ai.recover_time)],
        }
    }

    /// How long the blow itself is shown.
    fn live(&self, n: AttackId) -> f32 {
        use AttackId as A;
        let def = self.b.def;
        let ai = &def.ai;
        let bp = &ai.boss;
        let secs = match def.archetype {
            Archetype::Crawler => ai.lunge_time,
            Archetype::Flyer => ai.dive_time,
            Archetype::Brute | Archetype::Roller | Archetype::Rebounder => ai.charge_time.min(1.6),
            Archetype::Drifter => ai.charge_time,
            Archetype::Chimer if n == A::Shoulder => ai.bash_time,
            Archetype::Guard | Archetype::Bearer => ai.bash_time,
            Archetype::Burrower => ai.erupt_time,
            Archetype::Lobber => ai.shot_gap * f32::from(ai.shots) + 0.2,
            Archetype::Swarm => ai.dart_time,
            Archetype::Skimmer => ai.rake_time,
            Archetype::Grappler if n == A::Hook => ai.reel_time,
            Archetype::Grappler => ai.lunge_time,
            Archetype::Jetter if n == A::Jet => ai.dash_time,
            Archetype::Jetter => ai.shot_gap * f32::from(ai.shots) + 0.2,
            Archetype::Blinker if n == A::Step => ai.step_time,
            Archetype::Champion => own_move(def, n).map_or(0.5, |(_, m)| m.time),
            Archetype::Boss => match n {
                A::Slam => bp.slam_time,
                A::Dash => bp.dash_time,
                A::Inhale => bp.inhale_time,
                A::Beam => bp.beam_time,
                A::Pincer => bp.pincer_time,
                A::Pan | A::Beat => bp.pan_time,
                A::Cover => bp.cover_time,
                A::Swing | A::Broom => bp.swing_time,
                _ => 1.2,
            },
            Archetype::Rare => rare::BITE,
            _ => ai.attack_time,
        };
        // (Long enough to be seen for what it is.)
        secs.clamp(0.35, 2.4)
    }

    fn enter(&mut self, at: usize) {
        self.at = at;
        let (b, beat) = (&mut self.b, self.beats[at]);
        b.mode = beat.mode;
        b.t = beat.secs;
        if pose::braces(b.def) && b.mode == Mode::Chase {
            // (On its way to somebody, its clock says how far it has turned.)
            b.mode = Mode::Idle;
        }
        b.k = 1;
        // (A volley that goes on, a tide that is in.)
        b.meter = u8::MAX;
        b.hp = b.max_hp;
        b.n = AttackId::None;
        match self.act {
            Act::Rest if b.def.archetype != Archetype::Rare => b.phase = 0,
            // (One that hides stands there when it peeks.)
            Act::Stand if way(b.def) == Some(RareWay::Hide) => b.mode = Mode::Chase,
            Act::Stand if b.def.archetype == Archetype::Champion => b.mode = Mode::Chase,
            // (Idle it is a piece of furniture.)
            Act::Walk if b.def.archetype == Archetype::Shroud => b.mode = Mode::Chase,
            Act::Blow(n) => {
                if let Some((k, _)) = own_move(b.def, n) {
                    b.k = k as u8;
                    b.meter = 0;
                }
                b.n = n;
                // (It has seen somebody, or it would do nothing of the kind.)
                b.aggro = true;
                // (Down at somebody a little way off.)
                if b.def.archetype == Archetype::Flyer {
                    b.aim = V2::new(0.75 * f32::from(b.facing), 0.66);
                }
            }
            Act::Fall => {
                b.mode = Mode::Chase;
                if at > 0 {
                    b.hp = 0;
                }
            }
            _ => {}
        }
    }

    pub fn tick(&mut self, dt: f32) {
        self.b.t -= dt;
        if self.b.t > 0.0 {
            return;
        }
        let next = (self.at + 1) % self.beats.len();
        // (Nobody is to wait for a thing that only stands there to start over.)
        if self.beats.len() > 1 {
            self.enter(next);
        } else {
            self.b.t = self.beats[0].secs;
        }
    }

    /// Row of its sheet and how it is played, now.
    pub fn pose(&self) -> (&'static str, Clip) {
        (self.b.sprite_anim(self.vel()), pose::clip(&self.b))
    }

    /// How fast it would go if it went anywhere.
    pub fn vel(&self) -> V2 {
        if self.moving() {
            V2::new(60.0 * f32::from(self.b.facing), 0.0)
        } else {
            V2::ZERO
        }
    }

    /// Whether it covers ground (the floor goes by under it).
    pub fn moving(&self) -> bool {
        use AttackId as A;
        match self.act {
            Act::Walk => true,
            Act::Blow(n) => {
                self.b.mode == Mode::Attack
                    && (matches!(
                        n,
                        A::Charge
                            | A::Roll
                            | A::Dash
                            | A::Rush
                            | A::Rake
                            | A::Swoop
                            | A::Dart
                            | A::Scuttle
                            | A::Whirl
                            | A::Tumble
                            | A::Run
                            | A::SpringClean
                    ))
            }
            _ => false,
        }
    }

    /// How much of the wind-up is over (none: it isn't winding up).
    pub fn winding(&self) -> Option<f32> {
        (self.b.mode == Mode::Windup && self.b.alive())
            .then(|| 1.0 - (self.b.t / self.beats[self.at].secs.max(0.01)).clamp(0.0, 1.0))
    }

    /// Whether it lies open to blows now.
    pub fn open(&self) -> bool {
        self.b.alive()
            && matches!(self.b.mode, Mode::Recover | Mode::Stunned)
            && matches!(self.act, Act::Blow(_))
    }

    /// Of the way from its ceiling to the floor (0: up there): only for those that hang.
    pub fn dropped(&self) -> Option<f32> {
        if self.b.def.archetype != Archetype::Dropper {
            return None;
        }
        if self.b.hanging() && self.b.alive() {
            return Some(0.0);
        }
        let secs = self.beats[self.at].secs.max(0.01);
        Some(match self.b.mode {
            Mode::Fall => {
                let u = 1.0 - (self.b.t / secs).clamp(0.0, 1.0);
                u * u
            }
            _ => 1.0,
        })
    }
}

fn way(def: &EnemyDef) -> Option<RareWay> {
    def.ai.rare.as_ref().map(|r| r.way)
}

/// Whether it has a way of getting about that looks like more than standing.
fn walks(def: &EnemyDef) -> bool {
    match def.archetype {
        Archetype::Turret
        | Archetype::Dropper
        | Archetype::Burrower
        | Archetype::Ambusher
        | Archetype::Part => false,
        Archetype::Champion => {
            !def.flies() && def.ai.mini.as_ref().is_some_and(|m| !m.rooted) && def.speed > 0.0
        }
        Archetype::Boss => matches!(
            def.ai.boss.style.as_str(),
            "wraith" | "beacon" | "scales" | "keeper"
        ),
        Archetype::Rare => way(def) != Some(RareWay::Hide),
        _ => !def.flies(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::{catalog, life};
    use super::*;
    use crate::sheet::parse_manifest;

    /// Everybody can go through everything they have, on rows that are there, and no blow looks like
    /// standing about. (`-- --nocapture` prints who shows what.)
    #[test]
    fn everybody_goes_through_their_moves() {
        let json = include_str!("../../../../godot/assets/enemies/enemies.json");
        let sheets = parse_manifest(json).unwrap().0;
        for def in &catalog().kinds {
            let sheet = &sheets[&def.sprite];
            for phase in 1..=phases(def) {
                let acts = Show::acts(def, phase);
                assert!(acts.len() > 1, "{}", def.key);
                let at = |act| {
                    let mut s = Show::new(def, phase, act);
                    let mut rows = Vec::new();
                    for _ in 0..600 {
                        let (row, _) = s.pose();
                        if rows.last() != Some(&row) {
                            rows.push(row);
                        }
                        s.tick(0.02);
                    }
                    rows.truncate(6);
                    rows
                };
                let calm = at(Act::Stand);
                for act in acts {
                    let rows = at(act);
                    println!("{} p{phase} {act:?}: {}", def.key, rows.join(" > "));
                    for r in &rows {
                        let drawn = life::row_for(|a| sheet.animations.contains_key(a), r);
                        assert!(
                            drawn == *r || *r == "lunge" && drawn == "walk",
                            "{} {act:?}: no row {r}",
                            def.key
                        );
                    }
                    if act != Act::Stand {
                        assert!(
                            rows.iter().any(|r| !calm.contains(r)),
                            "{} {act:?} looks like standing about: {rows:?}",
                            def.key
                        );
                    }
                    if let Act::Blow(n) = act {
                        let w = windup_secs(def, n, phase);
                        // (The great sheet hangs there longer: everybody has to reach a lamp.)
                        let most = if n == AttackId::Cover { 2.7 } else { 2.0 };
                        assert!((0.3..most).contains(&w), "{} {n:?}: {w} s", def.key);
                    }
                }
            }
        }
    }
}
