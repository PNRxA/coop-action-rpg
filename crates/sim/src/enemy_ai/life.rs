//! What an ordinary foe shows between the rows its state names: a turn, a start when it notices somebody, the
//! settling after a blow, a look round when nothing happens, and from which side it was struck.
//!
//! All of it is worked out on every screen from looks at the replicated state, as its sounds are ([`super::cues`]), so
//! nothing is sent for it, and a sheet without such a row simply goes without. **None of it is ever in the way of a
//! fight**: a wind-up, a blow, an opening and a death are shown the moment the state says so, whatever else was going on.
//!
//! Rows a sheet may have besides those of [`EnemyBrain::sprite_anim`]:
//!
//! | Row | Shown |
//! | --- | --- |
//! | `turn` | once as it faces about; drawn facing the new way, so its first frames look back |
//! | `notice` | once as it notices somebody |
//! | `settle` | once after a blow or a fall that leads straight back to walking or hovering |
//! | `shake` | once as it comes to itself after having been stunned |
//! | `rise`, `lift` | once as it gets up from lying open |
//! | `<row>_look` | now and then instead of one round of a resting row (`idle_look`, `walk_look`, `hover_look`) |
//! | `hurt_back` | instead of `hurt`, when the blow came from behind |
//! | `<row>_hit` | once as it is struck while it lies open and no blow interrupts it (`exposed_hit`) |
//! | `flinch` | once as it is struck, for those that no blow interrupts |

use super::pose::{self, Clip};
use super::{EnemyBrain, Mode};
use crate::math::V2;
use crate::sheet::{SheetAnim, SheetDef};

/// Rows of standing, walking or hovering about, and what each may look like now and then.
const RESTS: [(&str, &str); 17] = [
    ("idle", "idle_look"),
    ("idle_thick", "idle_thick_look"),
    ("walk_thick", "walk_thick_look"),
    ("rest", "rest_look"),
    ("run", "run_look"),
    ("hidden", "hidden_look"),
    ("walk", "walk_look"),
    ("hover", "hover_look"),
    ("fly", "fly_look"),
    ("glide", "glide_look"),
    ("drift", "drift_look"),
    ("stroke", "stroke_look"),
    ("swim", "swim_look"),
    ("cling", "cling_look"),
    ("crawl", "crawl_look"),
    ("disguise", "disguise_look"),
    ("burrow", "burrow_look"),
];

/// Rows in which it lies open to blows and no blow changes its state, and what it shows once for each.
const OPEN: [(&str, &str); 10] = [
    ("tired", "tired_hit"),
    ("spent", "spent_hit"),
    ("dizzy", "dizzy_hit"),
    ("exposed", "exposed_hit"),
    ("stun", "stun_hit"),
    ("recover", "recover_hit"),
    ("stuck", "stuck_hit"),
    ("flat", "flat_hit"),
    ("tipped", "tipped_hit"),
    ("bare", "bare_hit"),
];

/// Seconds of nothing happening before it looks round: at least, and up to so many more.
const QUIET: (f32, f32) = (3.5, 5.0);

/// The sheet row to draw for `want`: itself, else the same pose of phase 1 (`beam_3` -> `beam`), else
/// what comes closest, else whatever this sheet has for standing around.
pub fn row_for(has: impl Fn(&str) -> bool, want: &'static str) -> &'static str {
    let base = want
        .strip_suffix("_2")
        .or_else(|| want.strip_suffix("_3"))
        .unwrap_or(want);
    let near = if want == "lunge" { "walk" } else { want };
    [
        want, base, near, "idle", "hover", "cling", "drift", "swim", "disguise",
    ]
    .into_iter()
    .find(|a| has(a))
    .unwrap_or("idle")
}

/// What was last seen of it.
#[derive(Debug, Clone, Copy, Default)]
struct Look {
    alive: bool,
    mode: Mode,
    facing: i8,
    aggro: bool,
    resting: bool,
    struck: bool,
    hurt: bool,
}

/// It is at nothing in particular, or on its way to somebody.
fn idle(m: Mode) -> bool {
    matches!(m, Mode::Idle | Mode::Chase | Mode::Prowl)
}

/// 0..1, another for every foe and every time.
fn roll(seed: u32, n: u32) -> f32 {
    let h = (seed ^ n.wrapping_mul(0x9e37_79b9)).wrapping_mul(0x85eb_ca6b);
    let h = (h ^ (h >> 15)).wrapping_mul(0xc2b2_ae35);
    ((h ^ (h >> 13)) % 1000) as f32 / 1000.0
}

/// The row and the frame of it to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shown {
    pub row: &'static str,
    pub frame: u32,
}

/// Follows one foe on one screen.
#[derive(Debug, Clone, Default)]
pub struct Life {
    seed: u32,
    /// How often it has looked round.
    looks: u32,
    row: &'static str,
    clip: Clip,
    /// Seconds into the row.
    t: f32,
    was: Option<Look>,
    /// A row that plays once over the one of its state.
    extra: Option<&'static str>,
    extra_t: f32,
    /// How long nothing has happened.
    quiet: f32,
    /// Time left in its state: what was last said, and counted on from there.
    said: f32,
    left: f32,
}

impl Life {
    /// `seed`: so that a crowd doesn't look round all at once.
    pub fn new(seed: u32) -> Self {
        Self {
            seed,
            ..Self::default()
        }
    }

    /// The next frame of it. `hurt`: the last snapshot said it reels, whatever its brain here knows.
    /// `calm`: nothing for its own sake (the calm picture).
    pub fn show(
        &mut self,
        b: &EnemyBrain,
        vel: V2,
        hurt: bool,
        calm: bool,
        sheet: &SheetDef,
        dt: f32,
    ) -> Shown {
        let has = |a: &str| sheet.animations.contains_key(a);
        let want = if hurt { "hurt" } else { b.sprite_anim(vel) };
        let mut row = row_for(has, want);
        let clip = if row == want && !hurt {
            pose::clip(b)
        } else {
            Clip::Row
        };
        let hurt = row == "hurt";
        let resting = b.alive() && RESTS.iter().any(|(r, _)| *r == row);
        let now = Look {
            alive: b.alive(),
            mode: b.mode,
            facing: b.facing,
            aggro: b.aggro,
            resting,
            struck: b.flashing(),
            hurt,
        };
        let was = self.was.replace(now).unwrap_or(now);
        if b.t == self.said {
            self.left -= dt;
        } else {
            (self.said, self.left) = (b.t, b.t);
        }

        if hurt && has("hurt_back") {
            // (Which way it was thrown says from where; it stays so until it has got over it.)
            let same = was.hurt && matches!(self.row, "hurt" | "hurt_back");
            let pushed = vel.x * f32::from(b.facing);
            if same && !(now.struck && !was.struck) {
                row = self.row;
            } else if pushed > 1.0 {
                row = "hurt_back";
            }
        }
        let again = hurt && now.struck && !was.struck;
        if self.row != row || self.clip != clip || again {
            (self.row, self.clip) = (row, clip);
            self.t = 0.0;
        } else {
            self.t += dt;
        }

        self.occur(was, now, has);
        self.look_round(now, was, calm, sheet, dt);
        if let Some(a) = self.extra.and_then(|x| sheet.animations.get(x)) {
            let f = (self.extra_t * a.fps) as u32;
            self.extra_t += dt;
            if f < a.frames {
                let row = self.extra.unwrap_or(self.row);
                return Shown { row, frame: f };
            }
            self.extra = None;
            self.t = 0.0;
        }
        let frame = sheet
            .animations
            .get(self.row)
            .map_or(0, |a| self.frame(a, b));
        Shown {
            row: self.row,
            frame,
        }
    }

    /// Whether something has happened that it shows by a row of its own.
    fn occur(&mut self, was: Look, now: Look, has: impl Fn(&str) -> bool) {
        if !now.resting {
            let hit = OPEN.iter().find(|(r, _)| *r == self.row).map(|x| x.1);
            if now.struck && !was.struck && hit.is_some_and(&has) {
                self.extra = hit;
                self.extra_t = 0.0;
            } else if self.extra != hit || !now.alive {
                self.extra = None;
            }
            return;
        }
        let met = was.alive && !was.hurt;
        let up = met
            && !was.resting
            && matches!(was.mode, Mode::Recover | Mode::Stunned)
            && now.mode != was.mode;
        let happened = [
            ("flinch", now.struck && !was.struck),
            ("shut", met && self.row == "hidden" && was.mode != now.mode),
            (
                "settle",
                met && matches!(was.mode, Mode::Attack | Mode::Fall) && now.mode != was.mode,
            ),
            ("shake", met && was.mode == Mode::Stunned),
            // (A sheet whose `rise` is its coming out of hiding has a `lift` for getting up.)
            ("lift", up),
            ("rise", up),
            ("turn", met && idle(was.mode) && was.facing != now.facing),
            ("notice", was.resting && now.aggro && !was.aggro),
        ];
        let next = happened.iter().find(|(r, yes)| *yes && has(r));
        if let Some((r, _)) = next {
            // (It faces about while it settles: the blow comes to rest first.)
            let busy = matches!(
                self.extra,
                Some("settle" | "shake" | "lift" | "rise" | "flinch")
            );
            if !(busy && matches!(*r, "turn" | "notice")) {
                self.extra = Some(r);
                self.extra_t = 0.0;
            }
            self.quiet = 0.0;
        } else if self.extra.is_some_and(|x| {
            // (A look round belongs to its row: getting up from it ends it.)
            RESTS.iter().any(|(r, look)| *look == x && *r != self.row)
        }) {
            self.extra = None;
        }
    }

    /// Nothing has happened for a while: at the end of a round of its row, one of another kind.
    fn look_round(&mut self, now: Look, was: Look, calm: bool, sheet: &SheetDef, dt: f32) {
        if !now.resting || !was.resting || self.extra.is_some() {
            self.quiet = 0.0;
            return;
        }
        self.quiet += dt;
        let roll = roll(self.seed, self.looks);
        if calm || self.quiet < QUIET.0 + QUIET.1 * roll {
            return;
        }
        let look = RESTS.iter().find(|(r, _)| *r == self.row).map(|x| x.1);
        let (Some(look), Some(a)) = (look, sheet.animations.get(self.row)) else {
            return;
        };
        let round = a.frames.max(1) as f32 / a.fps.max(0.1);
        if sheet.animations.contains_key(look) && self.t % round < dt {
            self.extra = Some(look);
            self.extra_t = 0.0;
            self.looks = self.looks.wrapping_add(1);
            self.quiet = 0.0;
        }
    }

    fn frame(&self, a: &SheetAnim, b: &EnemyBrain) -> u32 {
        let f = self.clip.frame(a, self.t);
        if a.last <= 0.0 || !b.winding_up() {
            return f;
        }
        // Its last look before it goes is kept for that moment, however long the wind-up is.
        let end = a.frames.max(1) - 1;
        if self.left <= a.last {
            end
        } else {
            f.min(end.saturating_sub(1))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{AttackId, enemy_def, kind_id};
    use super::*;
    use crate::sheet::parse_manifest;

    fn sheet(key: &str) -> SheetDef {
        let json = include_str!("../../../../godot/assets/enemies/enemies.json");
        parse_manifest(json).unwrap().0[key].clone()
    }

    fn grub() -> EnemyBrain {
        EnemyBrain::new(enemy_def(kind_id("shellgrub").unwrap()), V2::ZERO, 1)
    }

    const DT: f32 = 1.0 / 60.0;

    #[test]
    fn a_missing_sheet_row_falls_back_to_something_close() {
        let has = |rows: &'static [&'static str]| move |a: &str| rows.contains(&a);
        assert_eq!(row_for(has(&["beam_3", "beam"]), "beam_3"), "beam_3");
        assert_eq!(row_for(has(&["beam", "idle"]), "beam_3"), "beam");
        assert_eq!(row_for(has(&["swim"]), "aim"), "swim");
        assert_eq!(row_for(has(&["walk", "idle"]), "lunge"), "walk");
        assert_eq!(row_for(has(&[]), "aim"), "idle");
    }

    /// Under its sheet it gets up by `lift`: turning round waits for it, as it does for `rise`.
    #[test]
    fn it_gets_up_before_it_turns_round() {
        let s = sheet("swathe");
        let mut b = EnemyBrain::new(enemy_def(kind_id("swathe").unwrap()), V2::ZERO, 1);
        let mut l = Life::new(1);
        (b.mode, b.facing) = (Mode::Recover, 1);
        l.show(&b, V2::ZERO, false, false, &s, DT);
        b.mode = Mode::Chase;
        assert_eq!(l.show(&b, V2::ZERO, false, false, &s, DT).row, "lift");
        b.facing = -1;
        assert_eq!(l.show(&b, V2::ZERO, false, false, &s, DT).row, "lift");
    }

    /// Whatever it was busy with, a warning, a blow and its end are shown in the very frame that says so.
    #[test]
    fn nothing_is_ever_in_the_way_of_a_warning() {
        let s = sheet("shellgrub");
        let still = V2::ZERO;
        for busy in ["turn", "notice", "settle", "idle_look"] {
            let (mut l, mut b) = (Life::new(1), grub());
            l.show(&b, still, false, false, &s, DT);
            match busy {
                "turn" => b.facing = -b.facing,
                "notice" => b.aggro = true,
                "settle" => {
                    b.mode = Mode::Attack;
                    l.show(&b, still, false, false, &s, DT);
                    b.mode = Mode::Idle;
                }
                _ => {
                    for _ in 0..1000 {
                        if l.show(&b, still, false, false, &s, DT).row == busy {
                            break;
                        }
                    }
                }
            }
            assert_eq!(l.show(&b, still, false, false, &s, DT).row, busy);
            (b.mode, b.n, b.t) = (Mode::Windup, AttackId::Lunge, 0.38);
            let w = l.show(&b, still, false, false, &s, DT);
            assert_eq!((w.row, w.frame), ("windup", 0), "{busy}");
            (b.mode, b.t) = (Mode::Attack, 0.2);
            assert_eq!(l.show(&b, still, false, false, &s, DT).row, "lunge");
            b.hp = 0;
            assert_eq!(l.show(&b, still, false, false, &s, DT).row, "death");
        }
    }

    /// The last look of a wind-up comes just before the blow, also where wind-ups are longer, and where the
    /// time left is only told now and then.
    #[test]
    fn the_last_frame_of_a_windup_is_its_last_moment() {
        let s = sheet("shellgrub");
        let a = &s.animations["windup"];
        assert!(a.last > 0.0);
        for (secs, told_every) in [(0.38, 1), (0.76, 1), (0.38, 4)] {
            let (mut l, mut b) = (Life::new(1), grub());
            (b.mode, b.n, b.t) = (Mode::Windup, AttackId::Lunge, secs);
            let steps = (secs / DT) as u32;
            for i in 0..steps {
                let left = secs - i as f32 * DT;
                if i % told_every == 0 {
                    b.t = left;
                }
                let f = l.show(&b, V2::ZERO, false, false, &s, DT).frame;
                if (left - a.last).abs() > 2.0 * DT {
                    assert_eq!(f == a.frames - 1, left < a.last, "{secs} {left}: {f}");
                }
            }
        }
    }

    #[test]
    fn it_reels_away_from_the_blow_and_does_not_change_its_mind() {
        let s = sheet("shellgrub");
        for (push, row) in [(-80.0, "hurt"), (80.0, "hurt_back")] {
            let (mut l, mut b) = (Life::new(1), grub());
            b.facing = 1;
            l.show(&b, V2::ZERO, false, false, &s, DT);
            for v in [push, push * 0.5, 0.0] {
                assert_eq!(l.show(&b, V2::new(v, 0.0), true, false, &s, DT).row, row);
            }
        }
    }

    /// The calm picture has none of what it does for its own sake.
    #[test]
    fn a_calm_picture_has_nobody_looking_round() {
        let s = sheet("shellgrub");
        for calm in [false, true] {
            let (mut l, b) = (Life::new(1), grub());
            let looked = (0..1200)
                .filter(|_| l.show(&b, V2::ZERO, false, calm, &s, DT).row == "idle_look")
                .count();
            assert_eq!(looked > 0, !calm);
        }
    }

    /// Rows are only ever shown by the names this file and the brains know: a typing error would be a
    /// drawing nobody sees.
    #[test]
    fn every_row_of_ours_has_a_row_to_belong_to() {
        let json = include_str!("../../../../godot/assets/enemies/enemies.json");
        for (key, s) in parse_manifest(json).unwrap().0 {
            for (name, a) in &s.animations {
                if let Some(base) = name.strip_suffix("_look") {
                    assert!(s.animations.contains_key(base), "{key}: {name}");
                    assert!(RESTS.iter().any(|(r, l)| *r == base && l == name), "{key}");
                    assert!(!a.looping, "{key}: {name} would never end");
                }
                if matches!(
                    name.as_str(),
                    "turn" | "notice" | "settle" | "shake" | "flinch"
                ) {
                    assert!(!a.looping, "{key}: {name} would never end");
                }
            }
        }
    }
}
