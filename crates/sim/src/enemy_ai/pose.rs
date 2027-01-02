//! Which sheet row and which of its frames an enemy shows: a wind-up holds its drawn
//! anticipation pose until the strike, and the strike goes on from there instead of playing the
//! anticipation again. A pure function of the replicated brain state, so the zone and the
//! puppets show the same.
//!
//! Most sheets have a wind-up row of its own (played once, its last frame held). The others
//! start their attack row with the anticipation: frames `0..=held` belong to the wind-up.

use super::{Archetype, AttackId, EnemyBrain, EnemyDef, Mode, afterlit};
use crate::sheet::SheetAnim;

/// How to play a row. Frames count from the row's first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Clip {
    /// The row as the sheet defines it (looping or once).
    #[default]
    Row,
    /// Only this frame.
    Hold(u32),
    /// From the start up to this frame, then hold it.
    UpTo(u32),
    /// Once, starting at this frame.
    From(u32),
    /// Once on the row's own clock, but never a frame before this one (strikes whose hit is
    /// timed to a frame of the row).
    NotBefore(u32),
    /// From the start, and then over and over from this frame on.
    Into(u32),
    /// Loops these frames (first, last).
    Loop(u32, u32),
}

impl Clip {
    /// Frame of the row after `t` seconds.
    pub fn frame(self, a: &SheetAnim, t: f32) -> u32 {
        let last = a.frames.max(1) - 1;
        let f = (t.max(0.0) * a.fps) as u32;
        match self {
            Clip::Row if a.looping => f % (last + 1),
            Clip::Row => f,
            Clip::Hold(h) => h,
            Clip::UpTo(h) => f.min(h),
            Clip::From(s) => s + f,
            Clip::NotBefore(s) => f.max(s),
            Clip::Into(s) if f > last => s + f.saturating_sub(s) % (last.saturating_sub(s) + 1),
            Clip::Into(_) => f,
            Clip::Loop(lo, hi) => lo + f % (hi.saturating_sub(lo) + 1),
        }
        .min(last)
    }
}

/// An ambusher starts folding back up (`fold`) this long before it is done.
pub(super) const NECK_FOLD: f32 = 0.45;

/// Row and clip of a wind-up. `None`: this kind has none.
pub fn windup(def: &'static EnemyDef, attack: AttackId, phase: u8) -> Option<(&'static str, Clip)> {
    use AttackId as A;
    if let Some(row) = afterlit::windup_row(def, attack) {
        return Some((row, Clip::Row));
    }
    Some(match def.archetype {
        Archetype::Part => return None,
        // (Coiled under its stone; reared up, its eye on fire; its throat full.)
        Archetype::Crawler | Archetype::Flyer | Archetype::Turret => ("windup", Clip::Row),
        Archetype::Dropper if attack == A::Drop => ("drop_windup", Clip::Row),
        Archetype::Dropper => ("windup", Clip::Row),
        Archetype::Burrower => ("rumble", Clip::Row),
        Archetype::Grappler if attack == A::Hook => ("windup", Clip::Row),
        Archetype::Grappler => ("snap_windup", Clip::Row),
        Archetype::Summoner if attack == A::Hush => ("hush_windup", Clip::Row),
        Archetype::Summoner => ("play_windup", Clip::Row),
        Archetype::Champion => (super::champion::windup_row(def, attack), Clip::Row),
        Archetype::Rare => ("act", Clip::Row),
        Archetype::Boss => match def.ai.boss.style.as_str() {
            "wraith" => match attack {
                A::Dash => ("crouch", Clip::Row),
                A::Leap | A::Perch => ("rise", Clip::Row),
                _ => ("cast", Clip::Row),
            },
            "sough" => (super::sough::windup_row(attack, phase), Clip::Row),
            "beacon" => (super::beacon::windup_row(attack, phase), Clip::Row),
            "scales" => (super::scales::windup_row(attack, phase), Clip::Row),
            "keeper" => (super::keeper::windup_row(attack, phase), Clip::Row),
            // Fists overhead.
            _ if attack == A::Slam => ("slam", Clip::UpTo(1)),
            // The core blazes, no orb yet (summons and shards are cast from it too).
            _ => ("volley", Clip::UpTo(1)),
        },
        // Shell drawn in, bell swollen: rows named after what the body does.
        Archetype::Roller => ("tuck", Clip::Row),
        Archetype::Pulser => ("charge", Clip::Row),
        Archetype::Jetter if attack == A::Jet => ("jet_windup", Clip::Row),
        Archetype::Jetter => ("aim", Clip::Row),
        Archetype::Duelist => match attack {
            A::Overhead => ("over_windup", Clip::Row),
            A::Throw => ("throw_windup", Clip::Row),
            _ => ("sweep_windup", Clip::Row),
        },
        Archetype::Mender if attack == A::Puff => ("puff_windup", Clip::Row),
        Archetype::Mender => ("chant", Clip::Row),
        // Folds shut into a slit of light.
        Archetype::Blinker if attack == A::Step => ("fade", Clip::Row),
        Archetype::Blinker if attack == A::Throw => ("throw_windup", Clip::Row),
        Archetype::Douser if attack == A::Cap => ("cap_windup", Clip::Row),
        Archetype::Bristler if attack == A::Pins => ("swell", Clip::Row),
        // Arms up: held until the beat.
        Archetype::Chimer if attack == A::Strike => ("raise", Clip::Row),
        Archetype::Chimer => ("shove_windup", Clip::Row),
        Archetype::Drifter
        | Archetype::Douser
        | Archetype::Shroud
        | Archetype::Rebounder
        | Archetype::Bristler => ("windup", Clip::Row),
        Archetype::Blinker
        | Archetype::Leaper
        | Archetype::Sniper
        | Archetype::Bearer
        | Archetype::Crusher
        | Archetype::Splicer => ("windup", Clip::Row),
        Archetype::Ambusher
        | Archetype::Brute
        | Archetype::Guard
        | Archetype::Lobber
        | Archetype::Swarm
        | Archetype::Skimmer
        | Archetype::Warden => ("windup", Clip::Row),
    })
}

/// The strike has begun but nothing has been dealt yet: the slam before its impact, a glob or
/// bolt before it leaves. The rim of the wind-up stays on until then. (Every other attack is
/// live, or fires, the moment its wind-up ends.)
pub fn pre_impact(b: &EnemyBrain) -> bool {
    if !b.alive() || b.mode != Mode::Attack {
        return false;
    }
    let ai = &b.def.ai;
    match (b.def.archetype, b.n) {
        (Archetype::Turret, _) | (Archetype::Blinker, AttackId::Throw) => {
            b.t > ai.attack_time - ai.fire_at
        }
        // The sheet is falling; the cone is in the air.
        (Archetype::Shroud, _) => !super::shroud::strikes(b),
        (Archetype::Douser, AttackId::Snuff) => b.k == 0,
        (Archetype::Boss, AttackId::Slam) => b.t > ai.boss.slam_time - ai.boss.slam_impact_at,
        (Archetype::Boss, AttackId::Perch) => b.cd > 0.0,
        (Archetype::Boss, AttackId::Swing | AttackId::Broom) => {
            b.t > ai.boss.swing_time - ai.boss.swing_from
        }
        (Archetype::Boss, AttackId::Pan | AttackId::Beat) => {
            b.t > ai.boss.pan_time - ai.boss.pan_impact
        }
        (Archetype::Boss, AttackId::Cover) => b.t > ai.boss.cover_time - ai.boss.cover_fall,
        _ => afterlit::before_blow(b),
    }
}

/// Those that take their time to turn: on their way to somebody, their clock says how far they have got.
pub(super) fn braces(def: &EnemyDef) -> bool {
    matches!(
        def.archetype,
        Archetype::Guard | Archetype::Warden | Archetype::Bearer
    )
}

/// The clip of the row [`EnemyBrain::sprite_anim`] names, for the current state.
pub fn clip(b: &EnemyBrain) -> Clip {
    if !b.alive() || (b.stun_t > 0.0 && !b.def.is_boss()) {
        return Clip::Row;
    }
    if let Some(c) = afterlit::clip(b) {
        return c;
    }
    match b.mode {
        Mode::Windup => windup(b.def, b.n, b.phase).map_or(Clip::Row, |(_, c)| c),
        Mode::Attack => match (b.def.archetype, b.n) {
            // (Off like a shot, and then it only trembles.)
            (Archetype::Flyer | Archetype::Swarm | Archetype::Skimmer, _) => Clip::Into(1),
            // (Two frames to be off in, then the gallop.)
            (Archetype::Brute | Archetype::Roller, _) => Clip::Into(2),
            (Archetype::Jetter, AttackId::Jet) => Clip::Into(1),
            (Archetype::Champion, _) => super::champion::clip(b),
            // Up, then down until it lands.
            (Archetype::Douser, AttackId::Snuff) if b.k == 0 => Clip::UpTo(1),
            (Archetype::Douser, AttackId::Snuff) => Clip::Hold(2),
            (Archetype::Boss, n)
                if !matches!(
                    b.def.ai.boss.style.as_str(),
                    "wraith" | "sough" | "beacon" | "scales" | "keeper"
                ) =>
            {
                match n {
                    // Fists stay up, then come down on frame 3: the impact (`slam_impact_at`).
                    AttackId::Slam => Clip::NotBefore(1),
                    // An orb leaves the core at once and then one per lap.
                    AttackId::Volley if b.k > 0 => Clip::Loop(2, 4),
                    AttackId::Volley => Clip::Hold(5),
                    // Summon / shards: the core burns on, no muzzle flame.
                    _ => Clip::Loop(4, 5),
                }
            }
            _ => Clip::Row,
        },
        // It slaps down, and then it heaves.
        Mode::Recover if matches!(b.def.archetype, Archetype::Burrower | Archetype::Sniper) => {
            Clip::Into(2)
        }
        // As far round as it is, and not a moment further.
        Mode::Chase if braces(b.def) && b.t > 0.0 => {
            Clip::Hold((b.t / b.def.ai.turn_time.max(0.01) * 5.0) as u32)
        }
        // Into the wall, and then it stands there seeing stars.
        Mode::Stunned if matches!(b.def.archetype, Archetype::Brute | Archetype::Roller) => {
            Clip::Into(3)
        }
        // One pull of the bell for every stroke it swims.
        Mode::Chase if b.def.archetype == Archetype::Pulser => {
            let far = 1.0 - b.t / b.def.ai.stroke_time.max(0.01);
            Clip::Hold((far.clamp(0.0, 1.0) * 8.0).min(7.0) as u32)
        }
        // Stretched out over the floor: the neck stays down through the whole opening, and heaves.
        Mode::Recover if b.def.archetype == Archetype::Ambusher && b.t > NECK_FOLD => Clip::Into(3),
        _ => Clip::Row,
    }
}

#[cfg(test)]
mod tests {
    use super::super::boss::phase_for;
    use super::super::life;
    use super::super::show::attacks;
    use super::super::{catalog, enemy_def};
    use super::*;
    use crate::math::V2;
    use crate::sheet::{SheetManifest, parse_manifest};

    /// A row may be shorter than the part that is to go round.
    #[test]
    fn no_clip_shows_a_picture_its_row_has_not() {
        let clips = (0..5).flat_map(|n| {
            use Clip::*;
            [
                Row,
                Hold(n),
                UpTo(n),
                From(n),
                NotBefore(n),
                Into(n),
                Loop(n, 3),
            ]
        });
        for (clip, frames) in clips.flat_map(|c| (1..7).map(move |f| (c, f))) {
            for looping in [false, true] {
                let a = SheetAnim {
                    frames,
                    looping,
                    fps: 10.0,
                    ..sheets()["shellgrub"].animations["idle"].clone()
                };
                for t in 0..40 {
                    assert!(clip.frame(&a, t as f32 * 0.1 + 0.05) < frames, "{clip:?}");
                }
            }
        }
    }

    fn sheets() -> SheetManifest {
        let json = include_str!("../../../../godot/assets/enemies/enemies.json");
        parse_manifest(json).unwrap().0
    }

    fn brain(def: &'static EnemyDef, mode: Mode, n: AttackId, phase: u8) -> EnemyBrain {
        let mut b = EnemyBrain::new(def, V2::ZERO, 1);
        b.has_ceiling = def.archetype == Archetype::Dropper;
        (b.mode, b.n, b.phase, b.k) = (mode, n, phase, 1);
        b
    }

    /// Assist option: every attack's wind-up is longer by the factor, and what is worked out from
    /// how far it is (the beam's line, a splicer's thread) still runs from 0 to 1.
    #[test]
    fn longer_windups_stay_in_step() {
        for def in &catalog().kinds {
            for n in attacks(def) {
                let mut b = brain(def, Mode::Idle, AttackId::None, 1);
                b.windup_mul = 1.5;
                b.begin_windup(n, def.ai.windup, V2::ZERO);
                let mul = if matches!(n, AttackId::Step | AttackId::Tip) {
                    1.0
                } else {
                    1.5
                };
                let who = format!("{} {n:?}", def.key);
                assert!((b.t - def.ai.windup * mul).abs() < 1e-4, "{who}");
                let told = b.events.iter().any(|e| {
                    matches!(e, super::super::BrainEvent::Telegraph { secs, .. } if *secs == b.t)
                });
                assert!(told, "{who}: the telegraph says another length");
                if def.archetype == Archetype::Splicer {
                    let far = |b: &EnemyBrain| super::super::splicer::tying(b).unwrap().1;
                    assert!(far(&b) < 0.01, "{who}");
                    b.t *= 0.5;
                    assert!((far(&b) - 0.5).abs() < 0.01, "{who}");
                }
            }
        }
    }

    const RESTING: [&str; 20] = [
        "hidden",
        "idle_thick",
        "walk_thick",
        "drift",
        "swim",
        "disguise",
        "idle_2",
        "idle_3",
        "walk_2",
        "walk_3",
        "idle",
        "walk",
        "run",
        "hover",
        "glide",
        "glide_2",
        "glide_3",
        "fly",
        "cling",
        "crawl",
    ];

    /// Every kind and attack: the wind-up shows a drawn anticipation row that exists, holds its
    /// last frame, and never rests or walks; the strike shows an existing row too and doesn't
    /// start over with the anticipation. `-- --nocapture` prints the table.
    #[test]
    fn every_windup_holds_a_drawn_pose() {
        let sheets = sheets();
        let kinds = &catalog().kinds;
        assert_eq!(kinds.len(), 105);
        for k in kinds {
            let def = enemy_def(k.id);
            let sheet = &sheets[&def.sprite];
            for n in attacks(def) {
                let phases = match def.archetype {
                    Archetype::Boss => 1..=3,
                    // (Awake.)
                    Archetype::Champion => 1..=1,
                    _ => 0..=0,
                };
                for phase in phases {
                    // (An attack only the later phases know has no row for the earlier ones.)
                    let known = def.ai.boss.patterns.get(usize::from(phase).wrapping_sub(1));
                    if matches!(def.ai.boss.style.as_str(), "beacon" | "scales" | "keeper")
                        && !known
                            .is_some_and(|p| p.iter().any(|a| a.trim_end_matches('+') == n.name()))
                    {
                        continue;
                    }
                    let who = format!("{} {} p{phase}", def.key, n.name());
                    // Still or braking: never the walk row.
                    for vel in [V2::ZERO, V2::new(60.0, 0.0)] {
                        let w = brain(def, Mode::Windup, n, phase);
                        let row = w.sprite_anim(vel);
                        let (named, c) = windup(def, n, phase).expect(&who);
                        assert_eq!(row, named, "{who}");
                        assert_eq!(clip(&w), c, "{who}");
                        assert!(!RESTING.contains(&row), "{who}: rests in `{row}`");
                        let a = sheet
                            .animations
                            .get(row)
                            .unwrap_or_else(|| panic!("{who}: no row `{row}`"));
                        let held = c.frame(a, 30.0);
                        assert!(a.looping || held == c.frame(a, 60.0), "{who}");

                        let s = brain(def, Mode::Attack, n, phase);
                        let strike =
                            life::row_for(|r| sheet.animations.contains_key(r), s.sprite_anim(vel));
                        let sa = sheet
                            .animations
                            .get(strike)
                            .unwrap_or_else(|| panic!("{who}: no strike row `{strike}`"));
                        let first = clip(&s).frame(sa, 0.0);
                        if strike == row && !a.looping {
                            assert!(first >= held, "{who}: strike replays the wind-up");
                        }
                        if vel == V2::ZERO && phase <= 1 {
                            println!(
                                "{} | {} | {row} {c:?} (held {held}) | {strike} from {first}",
                                def.key,
                                n.name()
                            );
                        }
                    }
                }
            }
        }
    }

    /// The Colossus's fists: up for the whole wind-up, down on the frame of the impact.
    #[test]
    fn colossus_slam_lands_on_its_impact_frame() {
        let def = catalog()
            .kinds
            .iter()
            .find(|k| k.key == "colossus")
            .unwrap();
        let def = enemy_def(def.id);
        let bp = &def.ai.boss;
        assert_eq!(phase_for(bp, 1.0), 1);
        let a = &sheets()["colossus"].animations["slam"];
        let w = windup(def, AttackId::Slam, 1).unwrap().1;
        for i in 2..=(bp.slam_windup * 20.0) as u32 {
            assert_eq!(w.frame(a, 0.01 + i as f32 / 20.0), 1);
        }
        let c = clip(&brain(def, Mode::Attack, AttackId::Slam, 1));
        assert_eq!(c.frame(a, 0.0), 1);
        assert_eq!(c.frame(a, bp.slam_impact_at - 0.01), 2);
        assert_eq!(c.frame(a, bp.slam_impact_at + 0.01), 3);
        // The volley's first orb leaves at once: the muzzle flame shows from the first frame.
        let v = &sheets()["colossus"].animations["volley"];
        let c = clip(&brain(def, Mode::Attack, AttackId::Volley, 1));
        assert_eq!(c.frame(v, 0.0), 2);
        // The Bloomspitter's mouth is open when its glob leaves.
        let def = catalog()
            .kinds
            .iter()
            .find(|k| k.key == "bloomspitter")
            .unwrap();
        let def = enemy_def(def.id);
        let a = &sheets()["bloomspitter"].animations["attack"];
        let c = clip(&brain(def, Mode::Attack, AttackId::Spit, 0));
        assert_eq!(c.frame(a, def.ai.fire_at - 0.01), 2);
        assert_eq!(c.frame(a, def.ai.fire_at + 0.01), 3);
    }

    /// The rim lasts exactly until the hit: the frame the brain fires is the first without it.
    #[test]
    fn pre_impact_ends_when_the_strike_lands() {
        use super::super::{BrainEvent, Sense};
        let dt = 1.0 / 60.0;
        for (key, n) in [
            ("colossus", AttackId::Slam),
            ("bloomspitter", AttackId::Spit),
            ("kilnwraith", AttackId::Perch),
        ] {
            let def = enemy_def(super::super::kind_id(key).unwrap());
            let mut b = brain(def, Mode::Windup, n, 1);
            b.t = dt * 0.5;
            let targets = [V2::new(60.0, 0.0)];
            let (mut held, mut fired) = (0, false);
            for _ in 0..120 {
                b.tick(&Sense::new(dt, V2::ZERO, &targets));
                let ev = std::mem::take(&mut b.events);
                if ev.iter().any(|e| matches!(e, BrainEvent::Fire { .. })) {
                    fired = true;
                    break;
                }
                assert!(pre_impact(&b), "{key}: rim off before the hit");
                held += 1;
            }
            assert!(fired && held >= 5, "{key}: held {held}, fired {fired}");
            // (The perch re-arms per shot; `EnemyNode` only carries a wind-up's rim on.)
            assert!(!pre_impact(&b) || n == AttackId::Perch, "{key}");
        }
    }

    /// A puppet (state from the wire) shows what the zone shows.
    #[test]
    fn puppets_show_the_same_pose() {
        for k in &catalog().kinds {
            let def = enemy_def(k.id);
            for n in attacks(def) {
                for mode in [Mode::Windup, Mode::Attack] {
                    let auth = brain(def, mode, n, 2);
                    let mut pup = EnemyBrain::new(def, V2::ZERO, 1);
                    pup.has_ceiling = auth.has_ceiling;
                    pup.restore(&auth.wire());
                    assert_eq!(pup.sprite_anim(V2::ZERO), auth.sprite_anim(V2::ZERO));
                    assert_eq!(clip(&pup), clip(&auth), "{} {}", def.key, n.name());
                }
            }
        }
    }

    #[test]
    fn clips_stay_inside_the_row() {
        let a = SheetAnim {
            row: 0,
            col: 0,
            frames: 3,
            fps: 10.0,
            looping: false,
            last: 0.0,
        };
        for c in [
            Clip::Row,
            Clip::Hold(9),
            Clip::UpTo(9),
            Clip::From(2),
            Clip::NotBefore(1),
            Clip::Loop(1, 9),
        ] {
            for i in 0..50 {
                assert!(c.frame(&a, i as f32 * 0.05) < 3, "{c:?}");
            }
        }
        assert_eq!(Clip::UpTo(1).frame(&a, 0.0), 0);
        assert_eq!(Clip::UpTo(1).frame(&a, 5.0), 1);
        assert_eq!(Clip::From(1).frame(&a, 0.0), 1);
        assert_eq!(Clip::NotBefore(1).frame(&a, 0.21), 2);
    }
}
