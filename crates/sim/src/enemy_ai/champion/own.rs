//! What each mini-boss has that no other has: the hooks the shared fight calls, handed on to the
//! file of its biomes (`own_early`: Mossy Ruins, Crystal Caverns; `own_middle`: Cinderworks, Galewell;
//! `own_deep`: Slackwater, Plumbless; `own_eaves`: Eaves). Every hook has a default that does nothing, so a new one only
//! writes the few it needs.

use super::super::super::math::{Rect, V2};
use super::super::defs::{MoveDef, Own};
use super::super::pose::Clip;
use super::super::{Drive, EnemyBrain, Mode, Sense};
use super::{Danger, Posture, own_deep, own_early, own_eaves, own_middle};

/// The hooks. `b.meter`, `b.spot` and (simulation only) `b.mini.{a, b, spots}` are free for them; what
/// a puppet needs to draw or to test its own player must come from the replicated fields.
pub(super) trait Hooks: Sync {
    /// It has just woken.
    fn wake(&self, _b: &mut EnemyBrain) {}
    /// Every tick of the fight, before anything else; `Some`: this decides the tick.
    fn tick(&self, _b: &mut EnemyBrain, _s: &Sense, _foes: &[V2]) -> Option<Drive> {
        None
    }
    /// Whom it goes for (`None`: the nearest).
    fn target(&self, _b: &EnemyBrain, _s: &Sense, _foes: &[V2]) -> Option<V2> {
        None
    }
    /// Whether the move `i` may be used now on `t`.
    fn may(&self, _b: &EnemyBrain, _s: &Sense, _i: usize, _t: V2) -> bool {
        true
    }
    /// Whether its own move can touch somebody who stands at `at` (`None`: as its box, its ring or its
    /// shots say, see [`super::reach::reaches`]).
    fn reaches(&self, _b: &EnemyBrain, _s: &Sense, _m: &MoveDef, _at: V2) -> Option<bool> {
        None
    }
    /// Its own move is for more than hurting somebody: it is made with nobody in its reach too (but
    /// doesn't count as an answer to them: it goes on losing patience).
    fn for_itself(&self) -> bool {
        false
    }
    /// What the move just picked (`b.k`) is aimed at (`None`: the usual).
    fn aim(&self, _b: &EnemyBrain, _s: &Sense, _t: V2) -> Option<V2> {
        None
    }
    fn windup_mul(&self, _b: &EnemyBrain) -> f32 {
        1.0
    }
    fn speed_mul(&self, _b: &EnemyBrain) -> f32 {
        1.0
    }
    /// Fliers: how high over the floor between moves.
    fn hover(&self, _b: &EnemyBrain) -> Option<f32> {
        None
    }
    /// Any move's wind-up has started.
    fn windup(&self, _b: &mut EnemyBrain, _s: &Sense, _foes: &[V2]) {}
    /// Any move has gone live.
    fn begin(&self, _b: &mut EnemyBrain, _s: &Sense, _m: &MoveDef, _foes: &[V2]) {}
    /// Its own move is live: ends with [`super::finish`].
    fn attack(&self, b: &mut EnemyBrain, s: &Sense, m: &MoveDef, _foes: &[V2]) -> Drive {
        b.t -= s.dt;
        if b.t <= 0.0 {
            super::finish(b, s, m);
        }
        super::still(b, s)
    }
    /// Any move is over, its opening begins.
    fn finish(&self, _b: &mut EnemyBrain, _s: &Sense, _m: &MoveDef) {}
    /// An opening (or a stun) is over.
    fn recovered(&self, _b: &mut EnemyBrain, _s: &Sense) {}
    fn on_hit(&self, _b: &mut EnemyBrain, _knock: V2) {}
    /// Any blow, one that slides off its ward too (that is all such a one does).
    fn feels(&self, _b: &mut EnemyBrain, _knock: V2) {}
    /// Percent of a blow it takes.
    fn damage_pct(&self, _b: &EnemyBrain, _knock: V2) -> i32 {
        100
    }
    /// Open outside `Recover` and `Stunned`.
    fn open(&self, _b: &EnemyBrain) -> bool {
        false
    }
    /// Not open in its `Recover` or stun after all.
    fn shut(&self, _b: &EnemyBrain) -> bool {
        false
    }
    fn untouchable(&self, _b: &EnemyBrain) -> bool {
        false
    }
    /// How big it is drawn, hit and hits.
    fn scale(&self, _b: &EnemyBrain) -> f32 {
        1.0
    }
    /// Somebody struck one of its shots (`shot`: its key) out of the air.
    fn struck(&self, _b: &mut EnemyBrain, _shot: &str) {}
    /// Touching it hurts during its own move.
    fn body_hurts(&self, _b: &EnemyBrain) -> bool {
        false
    }
    /// The live box of its own move (default: the move's box, all the while).
    fn strike(&self, b: &EnemyBrain, feet: V2, m: &MoveDef) -> Option<Rect> {
        (m.hit[2] > 0.0).then(|| b.front_box(m.hit, feet))
    }
    /// Its own move is a burst of this radius right now.
    fn burst_radius(&self, _b: &EnemyBrain, _m: &MoveDef) -> Option<f32> {
        None
    }
    /// The marks of its own move (default: its box while it winds up).
    fn danger(&self, b: &EnemyBrain, feet: V2, m: &MoveDef) -> Vec<Danger> {
        if b.mode == Mode::Windup && m.hit[2] > 0.0 {
            vec![Danger::Box(b.front_box(m.hit, feet))]
        } else {
            Vec::new()
        }
    }
    /// The spot on the floor a leap or a plunge is marked at (default: where it is aimed).
    fn lands(&self, b: &EnemyBrain) -> V2 {
        b.aim
    }
    /// Turned over, tilted...
    fn posture(&self, _b: &EnemyBrain) -> Posture {
        Posture::default()
    }
    /// A sheet row instead of the usual one.
    fn row(&self, _b: &EnemyBrain, _moving: bool) -> Option<&'static str> {
        None
    }
    /// Those that fly: whether it sinks to the floor while it is open.
    fn sinks(&self, _b: &EnemyBrain) -> bool {
        true
    }
    /// How the row plays (`None`: as the sheet says).
    fn clip(&self, _b: &EnemyBrain) -> Option<Clip> {
        None
    }
}

struct Nothing;
impl Hooks for Nothing {}

fn hooks(b: &EnemyBrain) -> &'static dyn Hooks {
    let own = b.def.own();
    if own == Own::None {
        return &Nothing;
    }
    own_early::hooks(own)
        .or_else(|| own_middle::hooks(own))
        .or_else(|| own_deep::hooks(own))
        .or_else(|| own_eaves::hooks(own))
        .unwrap_or(&Nothing)
}

pub(super) fn wake(b: &mut EnemyBrain) {
    hooks(b).wake(b);
}
pub(super) fn tick(b: &mut EnemyBrain, s: &Sense, foes: &[V2]) -> Option<Drive> {
    hooks(b).tick(b, s, foes)
}
pub(super) fn target(b: &EnemyBrain, s: &Sense, foes: &[V2]) -> Option<V2> {
    hooks(b).target(b, s, foes)
}
pub(super) fn may(b: &EnemyBrain, s: &Sense, i: usize, t: V2) -> bool {
    hooks(b).may(b, s, i, t)
}
pub(super) fn reaches(b: &EnemyBrain, s: &Sense, m: &MoveDef, at: V2) -> Option<bool> {
    hooks(b).reaches(b, s, m, at)
}
pub(super) fn for_itself(b: &EnemyBrain) -> bool {
    hooks(b).for_itself()
}
pub(super) fn feels(b: &mut EnemyBrain, knock: V2) {
    hooks(b).feels(b, knock);
}
pub(super) fn aim(b: &EnemyBrain, s: &Sense, t: V2) -> Option<V2> {
    hooks(b).aim(b, s, t)
}
pub(super) fn windup_mul(b: &EnemyBrain) -> f32 {
    hooks(b).windup_mul(b)
}
pub(super) fn speed_mul(b: &EnemyBrain) -> f32 {
    hooks(b).speed_mul(b)
}
pub(super) fn hover(b: &EnemyBrain) -> Option<f32> {
    hooks(b).hover(b)
}
pub(super) fn windup(b: &mut EnemyBrain, s: &Sense, foes: &[V2]) {
    hooks(b).windup(b, s, foes);
}
pub(super) fn begin(b: &mut EnemyBrain, s: &Sense, m: &MoveDef, foes: &[V2]) {
    hooks(b).begin(b, s, m, foes);
}
pub(super) fn attack(b: &mut EnemyBrain, s: &Sense, m: &MoveDef, foes: &[V2]) -> Drive {
    hooks(b).attack(b, s, m, foes)
}
pub(super) fn finish(b: &mut EnemyBrain, s: &Sense, m: &MoveDef) {
    hooks(b).finish(b, s, m);
}
pub(super) fn recovered(b: &mut EnemyBrain, s: &Sense) {
    hooks(b).recovered(b, s);
}
pub(super) fn on_hit(b: &mut EnemyBrain, knock: V2) {
    hooks(b).on_hit(b, knock);
}
pub(super) fn damage_pct(b: &EnemyBrain, knock: V2) -> i32 {
    hooks(b).damage_pct(b, knock)
}
pub(super) fn open(b: &EnemyBrain) -> bool {
    hooks(b).open(b)
}
pub(super) fn untouchable(b: &EnemyBrain) -> bool {
    hooks(b).untouchable(b)
}
pub(super) fn body_hurts(b: &EnemyBrain) -> bool {
    hooks(b).body_hurts(b)
}
pub(super) fn strike(b: &EnemyBrain, feet: V2, m: &MoveDef) -> Option<Rect> {
    hooks(b).strike(b, feet, m)
}
pub(super) fn burst_radius(b: &EnemyBrain, m: &MoveDef) -> Option<f32> {
    hooks(b).burst_radius(b, m)
}
pub(super) fn danger(b: &EnemyBrain, feet: V2, m: &MoveDef) -> Vec<Danger> {
    hooks(b).danger(b, feet, m)
}
pub(super) fn row(b: &EnemyBrain, moving: bool) -> Option<&'static str> {
    hooks(b).row(b, moving)
}
pub(super) fn sinks(b: &EnemyBrain) -> bool {
    hooks(b).sinks(b)
}
pub(super) fn lands(b: &EnemyBrain) -> V2 {
    hooks(b).lands(b)
}
pub(super) fn shut(b: &EnemyBrain) -> bool {
    hooks(b).shut(b)
}
pub(super) fn scale(b: &EnemyBrain) -> f32 {
    hooks(b).scale(b)
}
pub(super) fn struck(b: &mut EnemyBrain, shot: &str) {
    hooks(b).struck(b, shot);
}
pub(super) fn clip(b: &EnemyBrain) -> Option<Clip> {
    hooks(b).clip(b)
}
pub(super) fn posture(b: &EnemyBrain) -> Posture {
    hooks(b).posture(b)
}
