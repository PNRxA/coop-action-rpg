//! **Mender** (Brinechoir): singing shells that keep their allies on their feet.
//!
//! - Stays behind the nearest ally ([`Sense::partner`], never another choir) as seen from its
//!   target, or keeps its distance when it is alone.
//! - **Chant**: when a foe within `heal_range` is hurt ([`Sense::wounded`]) it sings a long
//!   phrase (`Windup`; *any* hit breaks it, even one a shield absorbs), then the chord
//!   (`Attack`): every other foe in range gets `heal_pct` % of its Max HP back
//!   (`BrainEvent::Heal`). Bosses and other choirs are never healed ([`can_heal`]), so two of
//!   them can't keep each other alive.
//! - **Puff**: cornered (a player within `bite_range`), a weak puff of salt.

use super::super::math::{V2, approach};
use super::defs::{Archetype, EnemyDef};
use super::{AttackId, BrainEvent, Drive, EnemyBrain, Mode, Sense};

/// Whether a choir's chord mends this kind.
pub fn can_heal(d: &EnemyDef) -> bool {
    use Archetype::{Champion, Mender, Rare};
    !d.is_boss() && !matches!(d.archetype, Mender | Champion | Rare)
}

/// How far around it a chant mends that it sings now, or has just ended.
pub fn chanting(b: &EnemyBrain) -> Option<f32> {
    let sings = b.def.archetype == Archetype::Mender
        && b.n == AttackId::Chant
        && matches!(b.mode, Mode::Windup | Mode::Attack);
    sings.then_some(b.def.ai.heal_range)
}

pub(super) fn tick(b: &mut EnemyBrain, s: &Sense) -> Drive {
    let dt = s.dt;
    let def = b.def;
    let ap = &def.ai;
    let fast = b.speed_mul();
    let brake = Drive::ground(approach(s.vel.x, 0.0, 900.0 * dt));
    match b.mode {
        Mode::Windup => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Attack;
                b.t = ap.attack_time;
                if b.n == AttackId::Chant {
                    b.events.push(BrainEvent::Heal {
                        range: ap.heal_range,
                        pct: ap.heal_pct,
                    });
                } else {
                    let f = f32::from(b.facing);
                    b.events.push(BrainEvent::Fire {
                        kind: ap.projectile,
                        pos: s.pos + V2::new(f * 16.0, -12.0),
                        vel: V2::new(f * 50.0, 0.0),
                        delay: 0.0,
                    });
                }
            }
            return brake;
        }
        Mode::Attack => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Recover;
                b.t = ap.recover_time / fast;
            }
            return brake;
        }
        Mode::Recover => {
            b.t -= dt;
            if b.t <= 0.0 {
                b.mode = Mode::Idle;
                // (The puff doesn't cost it its song.)
                b.cd = if b.n == AttackId::Chant {
                    ap.cooldown / fast
                } else {
                    b.cd.max(0.8)
                };
            }
            return brake;
        }
        _ => {}
    }
    let target = b.nearest(s, b.sight(), b.sight_y(96.0));
    b.aggro = target.is_some();
    let Some(t) = target else {
        b.mode = Mode::Idle;
        if b.blocked_ahead(s) {
            b.facing = -b.facing;
        } else if (s.pos.x - b.home.x).abs() > ap.patrol_radius {
            b.facing = if s.pos.x > b.home.x { -1 } else { 1 };
        }
        return Drive::ground(f32::from(b.facing) * def.speed * fast);
    };
    b.mode = Mode::Chase;
    let dx = t.x - s.pos.x;
    if dx.abs() <= ap.bite_range && (t.y - s.pos.y).abs() < 40.0 && b.k == 0 {
        // Cornered (`k`: once per approach).
        b.k = 1;
        b.face_toward(t.x, s.pos.x);
        b.begin_windup(AttackId::Puff, ap.bite_windup, t);
        return brake;
    }
    if dx.abs() > ap.bite_range * 1.8 {
        b.k = 0;
    }
    if b.cd <= 0.0 && s.wounded {
        b.face_toward(t.x, s.pos.x);
        b.begin_windup(AttackId::Chant, ap.windup, s.pos);
        return brake;
    }
    // Where to stand: behind the ally, else simply away.
    let to = match s.partner {
        Some(p) if (p.x - s.pos.x).abs() < def.aggro => {
            let behind = if p.x >= t.x { 1.0 } else { -1.0 };
            p.x + behind * ap.keep_away * 0.5
        }
        _ if dx.abs() < ap.keep_away => s.pos.x - dx.signum() * 40.0,
        _ => s.pos.x,
    };
    if let Some(d) = b.walk_to(s, to) {
        return d;
    }
    b.face_toward(t.x, s.pos.x);
    brake
}

/// Any hit breaks a chant.
pub(super) fn on_hit(b: &mut EnemyBrain) {
    if b.mode == Mode::Windup {
        b.mode = Mode::Recover;
        b.t = b.def.ai.recover_time;
    }
}
