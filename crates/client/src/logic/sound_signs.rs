//! Signs at the edge of the view, engine-free: which dangers and calls outside it get one, and where.
//! Blows and shots meant for the player always do; everything else one could only hear with
//! Settings -> Access -> Sounds as signs. Each kind has a shape of its own; the
//! pointer beside it says which way. `nodes::sound_signs` draws them.

use super::enemy_ai::AttackId;
use super::math::{Rect, V2};

/// What a sign stands for, most important first. The order is the sheet's row order too
/// (`tools/artgen/redraw/ui_signs.py`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// A boss roars or winds up.
    Boss,
    /// A friend is down or calls for help.
    Friend,
    /// A foe winds up.
    Foe,
    /// A shot on its way here.
    Shot,
    /// A bell: the tide, a trial.
    Bell,
    /// Steam, gusts, ledges.
    Hazard,
}

impl Kind {
    pub const ALL: [Kind; 6] = [
        Kind::Boss,
        Kind::Friend,
        Kind::Foe,
        Kind::Shot,
        Kind::Bell,
        Kind::Hazard,
    ];
    /// The name in logs.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Boss => "boss",
            Kind::Friend => "friend",
            Kind::Foe => "foe",
            Kind::Shot => "shot",
            Kind::Bell => "bell",
            Kind::Hazard => "hazard",
        }
    }
    /// The sign of a one-off sound, and how long it stays (seconds). Wind-ups, shots and downed
    /// friends are read from the world instead, for as long as they last.
    pub fn of_sound(event: &str) -> Option<(Kind, f32)> {
        Some(match event {
            "ping_help" | "ping_danger" => (Kind::Friend, 4.0),
            "tide_bell" | "trial_bell" | "hollow_turn" => (Kind::Bell, 4.0),
            "hazard_vent_warning" | "hazard_gust_warning" | "light_going" => (Kind::Hazard, 1.5),
            // Old Fathom's hands and head wind up; what threatens the lamp or the floor stays longer.
            "fathom_lift" | "fathom_draw" | "fathom_tap" | "fathom_cock" | "fathom_breath"
            | "fathom_swell" | "fathom_tremble" => (Kind::Boss, 1.5),
            "fathom_reach" | "fathom_cover" | "fathom_haul" => (Kind::Boss, 3.0),
            "fathom_shed" => (Kind::Hazard, 1.5),
            "fathom_lamp_low" | "haul_dark" | "haul_spill" => (Kind::Hazard, 3.0),
            "keeper_sheet_up" => (Kind::Boss, 2.5),
            e if e.ends_with("_roar") || e.ends_with("_wake") => (Kind::Boss, 3.0),
            _ => return None,
        })
    }
}

/// Signs at once; the most important stay.
pub const MAX: usize = 6;
/// Side of a sign (px) with its pointer.
pub const SIZE: f32 = 24.0;
/// The signs' centres run along this frame, inside the view: clear of the bars at the bottom and
/// the player frame's top.
const FRAME: Rect = Rect {
    pos: V2::new(16.0, 62.0),
    size: V2::new(608.0, 226.0),
};
/// The view.
const VIEW: Rect = Rect {
    pos: V2::new(0.0, 0.0),
    size: V2::new(640.0, 360.0),
};

/// A sign on screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sign {
    pub kind: Kind,
    /// Centre, in view coordinates.
    pub at: V2,
    /// The way it points, in eighths of a turn clockwise from the right (y down).
    pub dir: u8,
}

/// Whether a point of the view is on screen.
pub fn on_screen(p: V2) -> bool {
    p.x >= VIEW.pos.x
        && p.y >= VIEW.pos.y
        && p.x <= VIEW.pos.x + VIEW.size.x
        && p.y <= VIEW.pos.y + VIEW.size.y
}

/// Whether a shot at `pos` flying with `vel` comes near `me` within the next second and a half.
pub fn comes_near(pos: V2, vel: V2, me: V2) -> bool {
    let d = me - pos;
    let v2 = vel.x * vel.x + vel.y * vel.y;
    if v2 < 1.0 {
        return d.length() < 80.0;
    }
    let t = ((d.x * vel.x + d.y * vel.y) / v2).clamp(0.0, 1.5);
    (d - vel * t).length() < 90.0
}

/// A blow that lands further than this from somebody isn't for them.
const AIMED_NEAR: f32 = 200.0;

/// Whether a wind-up is a blow meant for `me` (these have a sign for everybody, not only with
/// *Sounds as signs*): of everyone in the zone (`others`: the rest who stand) I am the nearest to what it
/// aims at, and it isn't something else altogether (an event's beacon; a boss's leap to its perch is
/// for everybody). Calls, chants and threads hurt nobody by themselves.
pub fn meant_for_me(
    attack: AttackId,
    aim: V2,
    me: V2,
    others: impl IntoIterator<Item = V2>,
    boss: bool,
) -> bool {
    use AttackId::{Chant, Conjure, Splice, Summon};
    if matches!(attack, Chant | Conjure | Splice | Summon) {
        return false;
    }
    let mine = (aim - me).length();
    if !boss && mine > AIMED_NEAR {
        return false;
    }
    others.into_iter().all(|o| mine <= (aim - o).length())
}

/// The point of a body (view coordinates) that is nearest to the picture: a body of which something can
/// be seen needs no sign.
pub fn nearest_to_view(body: Rect) -> V2 {
    let c = VIEW.pos + VIEW.size * 0.5;
    let to = body.pos + body.size;
    V2::new(c.x.clamp(body.pos.x, to.x), c.y.clamp(body.pos.y, to.y))
}

fn boxed(at: V2) -> Rect {
    Rect::new(at.x - SIZE / 2.0, at.y - SIZE / 2.0, SIZE, SIZE)
}

/// Signs for `cues` (kind, where it is in view coordinates). Things on screen get none. Two of a
/// kind in the same place share a sign; a sign steps inwards until it touches no other one and
/// none of `taken` (the co-op markers at the edge).
pub fn plan(cues: &[(Kind, V2)], taken: &[Rect]) -> Vec<Sign> {
    let mut cues: Vec<(Kind, V2)> = cues.iter().copied().filter(|c| !on_screen(c.1)).collect();
    let c = FRAME.pos + FRAME.size * 0.5;
    let half = FRAME.size * 0.5;
    cues.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then((a.1 - c).length().total_cmp(&(b.1 - c).length()))
    });
    let mut out: Vec<Sign> = Vec::new();
    for (kind, p) in cues {
        let d = p - c;
        let s = (half.x / d.x.abs().max(1e-3)).min(half.y / d.y.abs().max(1e-3));
        let mut at = c + d * s;
        let eighth = (d.y.atan2(d.x) / std::f32::consts::FRAC_PI_4).round() as i32;
        let dir = eighth.rem_euclid(8) as u8;
        if out
            .iter()
            .any(|o| o.kind == kind && (o.at - at).length() < SIZE)
        {
            continue;
        }
        let step = if at.x < c.x { 6.0 } else { -6.0 };
        for _ in 0..24 {
            let r = boxed(at);
            if !taken.iter().any(|t| t.intersects(&r))
                && !out.iter().any(|o| boxed(o.at).intersects(&r))
            {
                break;
            }
            at.x += step;
        }
        out.push(Sign {
            kind,
            at: V2::new(at.x.round(), at.y.round()),
            dir,
        });
        if out.len() == MAX {
            break;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_out_of_sight_gets_a_sign_and_it_points_there() {
        let signs = plan(
            &[
                (Kind::Foe, V2::new(300.0, 200.0)),
                (Kind::Foe, V2::new(-150.0, 175.0)),
                (Kind::Bell, V2::new(320.0, -400.0)),
            ],
            &[],
        );
        assert_eq!(signs.len(), 2);
        assert_eq!((signs[0].kind, signs[0].dir), (Kind::Foe, 4), "left");
        assert!(signs[0].at.x < 20.0);
        assert_eq!((signs[1].kind, signs[1].dir), (Kind::Bell, 6), "up");
    }

    #[test]
    fn signs_never_lie_on_each_other_and_the_important_stay() {
        let mut cues: Vec<(Kind, V2)> = (0..12)
            .map(|i| (Kind::Hazard, V2::new(900.0, 40.0 * i as f32)))
            .collect();
        cues.push((Kind::Friend, V2::new(900.0, 180.0)));
        cues.push((Kind::Boss, V2::new(900.0, 182.0)));
        let label = Rect::new(560.0, 160.0, 78.0, 12.0);
        let signs = plan(&cues, &[label]);
        assert_eq!(signs.len(), MAX);
        assert_eq!(signs[0].kind, Kind::Boss);
        assert_eq!(signs[1].kind, Kind::Friend);
        for (i, a) in signs.iter().enumerate() {
            assert!(!boxed(a.at).intersects(&label));
            assert!(VIEW.intersects(&boxed(a.at)));
            for b in &signs[i + 1..] {
                assert!(!boxed(a.at).intersects(&boxed(b.at)), "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn two_of_a_kind_in_one_place_share_a_sign() {
        let cues = [
            (Kind::Foe, V2::new(-100.0, 180.0)),
            (Kind::Foe, V2::new(-120.0, 185.0)),
        ];
        assert_eq!(plan(&cues, &[]).len(), 1);
    }

    /// `who_strikes_from_out_of_view` (crates/sim, `enemy_ai/tests_view.rs`) lists who does and from how
    /// far; wherever that is, the sign is there.
    #[test]
    fn a_blow_from_out_of_view_is_announced_to_whom_it_is_meant_for() {
        let me = V2::new(0.0, 0.0);
        let friend = V2::new(500.0, 0.0);
        for attack in [
            AttackId::Dash,
            AttackId::Glint,
            AttackId::Lob,
            AttackId::Own,
        ] {
            assert!(
                meant_for_me(attack, V2::new(0.0, -12.0), me, [], false),
                "alone"
            );
            assert!(meant_for_me(
                attack,
                V2::new(20.0, -12.0),
                me,
                [friend],
                false
            ));
            assert!(!meant_for_me(
                attack,
                V2::new(490.0, 0.0),
                me,
                [friend],
                false
            ));
        }
        assert!(!meant_for_me(AttackId::Chant, me, me, [], false), "no blow");
        let beacon = V2::new(900.0, 0.0);
        assert!(!meant_for_me(AttackId::Dive, beacon, me, [], false));
        assert!(
            meant_for_me(AttackId::Perch, beacon, me, [], true),
            "a boss"
        );
        for (x, y) in [
            (678.0, 0.0),
            (-420.0, -208.0),
            (0.0, -213.0),
            (-540.0, 170.0),
        ] {
            // (The player in the middle of the picture.)
            let body = Rect::new(320.0 + x - 10.0, 208.0 + y - 24.0, 20.0, 24.0);
            let signs = plan(&[(Kind::Foe, nearest_to_view(body))], &[]);
            assert_eq!(signs.len(), 1, "{x},{y}");
        }
        // A head or a tail in the picture is enough.
        let peeks = Rect::new(-60.0, 100.0, 64.0, 64.0);
        assert!(plan(&[(Kind::Foe, nearest_to_view(peeks))], &[]).is_empty());
    }

    #[test]
    fn a_shot_counts_when_it_comes_here() {
        let me = V2::new(0.0, 0.0);
        assert!(comes_near(V2::new(-400.0, 10.0), V2::new(300.0, 0.0), me));
        assert!(!comes_near(V2::new(-400.0, 10.0), V2::new(-300.0, 0.0), me));
        assert!(!comes_near(V2::new(-400.0, 300.0), V2::new(300.0, 0.0), me));
    }

    #[test]
    fn every_warning_without_words_of_its_own_has_a_sign() {
        use crate::logic::sounds::{Cap, TELLS};
        for t in TELLS.iter().filter(|t| t.warning && t.cap != Cap::WindUp) {
            // (Low health is the player's own: the red edge.)
            assert!(
                t.event == "player_low_health" || Kind::of_sound(t.event).is_some(),
                "{}: a warning needs a sign in logic/sound_signs.rs",
                t.event
            );
        }
    }
}
