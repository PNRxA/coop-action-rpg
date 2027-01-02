//! Weapon moves: the attack rows each melee class has of its own, and which of them a swing shows.
//!
//! The simulation knows one swing per direction (`movement.rs`); everything here is how it looks.
//! Poses and times come from `tools/artgen/moves_poses.py` through `anim.json` ("moves"), the
//! pictures from `characters/moves/<class>.pack`. A class without an entry, a look without a melee
//! weapon and a missing pack all show the base sheet's plain slashes.
//!
//! Nothing of it is sent: the receiving game knows the other one's animation state, the weapon
//! they show and each `AttackStarted`, and counts their combo itself ([`ComboGuess`]).

use std::collections::{BTreeMap, VecDeque};

use coop_protocol::AnimState;
use coop_sim::weapon::WeaponClass;
use serde::Deserialize;

/// One attack animation.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Move {
    /// Which frame is the blow itself.
    pub strike: usize,
    /// Cell of the class's pack per frame, and how long each is shown.
    pub cells: Vec<u32>,
    pub secs: Vec<f32>,
    /// A side blow that comes from below: its arc is drawn upside down.
    #[serde(default)]
    pub back: bool,
    /// The effect begins with the striking frame; this much of it has happened by then.
    #[serde(default)]
    pub lead: f32,
    /// How far beside its usual line a thrust's effect lies (px, facing right).
    #[serde(default)]
    pub off: [f32; 2],
}

/// How the effect of a blow hangs on its picture.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Trail {
    pub back: bool,
    pub lead: f32,
    pub off: [f32; 2],
}

impl Move {
    pub fn trail(&self) -> Trail {
        Trail {
            back: self.back,
            lead: self.lead,
            off: self.off,
        }
    }

    /// When the striking frame begins.
    pub fn strike_at(&self) -> f32 {
        self.secs.iter().take(self.strike).sum()
    }

    pub fn length(&self) -> f32 {
        self.secs.iter().sum()
    }

    /// The cell after `t` seconds (the last one stays).
    pub fn cell_at(&self, t: f32) -> u32 {
        let mut end = 0.0;
        for (cell, secs) in self.cells.iter().zip(&self.secs) {
            end += secs;
            // (Sixtieths of a second don't add up exactly.)
            if t < end - 1e-3 {
                return *cell;
            }
        }
        self.cells.last().copied().unwrap_or(0)
    }
}

/// The moves of one class.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct ClassMoves {
    /// Rows of cells in the pack's sheets.
    pub rows: u32,
    pub moves: BTreeMap<String, Move>,
}

/// Where a pack (`characters/moves/<class>.pack`) keeps each part's pictures: `LBMOVES1`, the length of
/// the JSON index (u32, little endian), the index, the PNGs.
#[derive(Debug, Clone, PartialEq)]
pub struct PackIndex {
    pub rows: u32,
    /// File stem (`body_01`, `body_01_dye`) -> where in the file, and how long.
    pub files: BTreeMap<String, (u64, u64)>,
}

impl PackIndex {
    /// Bytes before the index.
    pub const HEAD: usize = 12;

    /// How long the index is, from the file's first [`Self::HEAD`] bytes.
    pub fn length(head: &[u8]) -> Option<usize> {
        let n = head.strip_prefix(b"LBMOVES1")?.get(..4)?;
        usize::try_from(u32::from_le_bytes(n.try_into().ok()?)).ok()
    }

    /// Reads the index at the beginning of `bytes`.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        #[derive(Deserialize)]
        struct Raw {
            rows: u32,
            files: BTreeMap<String, (u64, u64)>,
        }
        let end = Self::HEAD.checked_add(Self::length(bytes)?)?;
        let raw: Raw = serde_json::from_slice(bytes.get(Self::HEAD..end)?).ok()?;
        let files = raw.files.into_iter();
        Some(Self {
            rows: raw.rows,
            files: files
                .map(|(k, (at, n))| (k, (at + end as u64, n)))
                .collect(),
        })
    }
}

/// One swing, as far as its picture goes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Swing {
    /// Position in the combo.
    pub step: u8,
    /// The combo's last blow, or a charged one.
    pub finish: bool,
}

impl Swing {
    pub fn new(step: u8, combo: u8, heavy: bool) -> Self {
        Self {
            step,
            finish: heavy || combo > 1 && step + 1 == combo,
        }
    }
}

/// Whether `anim` is a swing.
pub fn is_attack(anim: AnimState) -> bool {
    matches!(
        anim,
        AnimState::AttackSide | AnimState::AttackUp | AnimState::AttackDown
    )
}

impl ClassMoves {
    /// The move that shows `swing` in the direction of `anim` (an attack), on the ground or off it.
    pub fn pick(&self, anim: AnimState, air: bool, swing: Swing) -> Option<&Move> {
        let (own, plain) = match anim {
            AnimState::AttackUp => ("up", "up"),
            AnimState::AttackDown => ("down", "down"),
            // (A class without a finish of its own goes on taking turns.)
            _ if swing.finish && self.moves.contains_key("finish") => ("finish", "side"),
            _ if swing.step % 2 == 1 => ("side_b", "side"),
            _ => ("side", "side"),
        };
        let row = |r: &str| self.moves.get(r);
        let off = |r: &str| row(&format!("air_{r}"));
        // (A side blow in the air that has no row of its own shows the plain one's.)
        air.then(|| off(own).or_else(|| off(plain)))
            .flatten()
            .or_else(|| row(own))
            .or_else(|| row(plain))
    }

    /// Previews: a whole combo after one another with a breath between, again and again.
    pub fn show(&self, class: WeaponClass, anim: AnimState, t: f32) -> Option<u32> {
        let p = class.params();
        let steps = if anim == AnimState::AttackSide {
            p.combo.max(1)
        } else {
            1
        };
        let picks: Vec<&Move> = (0..steps)
            .filter_map(|s| self.pick(anim, false, Swing::new(s, p.combo, false)))
            .collect();
        let last = picks.last()?;
        let lead = p.cooldown * (picks.len() - 1) as f32;
        let t = t.max(0.0) % (lead + last.length() + 0.35);
        let i = ((t / p.cooldown) as usize).min(picks.len() - 1);
        Some(picks[i].cell_at(t - p.cooldown * i as f32))
    }
}

/// Counts somebody else's combo from their `AttackStarted`s, and keeps each swing until the puppet
/// shows it (the event and the state with the animation come in either order).
#[derive(Debug, Default)]
pub struct ComboGuess {
    last: Option<(f64, u8)>,
    coming: VecDeque<(f64, Swing)>,
}

/// A combo goes on this long after the pause between two swings (`MoveParams::combo_window`), and a bit:
/// events come unevenly.
const WINDOW: f64 = 0.3 + 0.08;
/// One the puppet never showed is forgotten.
const LATE: f64 = 0.3;

impl ComboGuess {
    /// They swung (an `AttackStarted` came in at `now`). Returns what kind of swing it is.
    pub fn swung(&mut self, now: f64, class: Option<WeaponClass>, heavy: bool) -> Swing {
        let Some(p) = class.filter(|c| !c.is_far()).map(WeaponClass::params) else {
            return Swing::default();
        };
        let step = match self.last {
            Some((at, step)) if !heavy && now - at <= f64::from(p.cooldown) + WINDOW => {
                (step + 1) % p.combo.max(1)
            }
            _ => 0,
        };
        // (A charged blow ends a combo.)
        self.last = (!heavy).then_some((now, step));
        let swing = Swing::new(step, p.combo, heavy);
        self.coming.push_back((now, swing));
        while self.coming.len() > 4 {
            self.coming.pop_front();
        }
        swing
    }

    /// The swing the puppet begins now, if any. `attacking`: its animation is a swing.
    pub fn due(&mut self, now: f64, attacking: bool) -> Option<Swing> {
        while self.coming.front().is_some_and(|(at, _)| now > at + LATE) {
            self.coming.pop_front();
        }
        if !attacking {
            return None;
        }
        self.coming.pop_front().map(|(_, swing)| swing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::movement::MoveParams;
    use crate::logic::paperdoll::AnimSheet;
    use crate::logic::skills::data::class_key;

    const SIDES: [AnimState; 3] = [
        AnimState::AttackSide,
        AnimState::AttackUp,
        AnimState::AttackDown,
    ];

    fn melee() -> impl Iterator<Item = WeaponClass> {
        WeaponClass::ALL.into_iter().filter(|c| !c.is_far())
    }

    fn sheet() -> AnimSheet {
        let dir = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../godot/assets/characters/anim.json"
        );
        AnimSheet::from_json(&std::fs::read_to_string(dir).unwrap()).unwrap()
    }

    /// Classes drawn so far.
    fn drawn(s: &AnimSheet) -> Vec<(WeaponClass, &ClassMoves)> {
        melee()
            .filter_map(|c| Some((c, s.moves.get(class_key(c))?)))
            .collect()
    }

    /// A blow's picture and its time agree: the striking frame shows while the blow is live, no later
    /// than the plain slash's (18 pictures a second, the second one strikes), and a press shows
    /// something else at once.
    #[test]
    fn a_blow_shows_when_it_lands() {
        let s = sheet();
        let p = MoveParams::default();
        assert_eq!(drawn(&s).len(), melee().count(), "a class without its rows");
        for (class, m) in drawn(&s) {
            for anim in SIDES {
                for air in [false, true] {
                    for step in 0..=class.params().combo {
                        for heavy in [false, true] {
                            let what = format!("{class:?} {anim:?} air={air} step={step}");
                            let swing = Swing::new(step, class.params().combo, heavy);
                            let mv = m.pick(anim, air, swing).expect(&what);
                            assert_eq!(mv.cells.len(), mv.secs.len(), "{what}");
                            assert!(mv.strike >= 1, "{what}: no wind-up");
                            assert!(mv.strike_at() <= 1.0 / 18.0 + 1e-3, "{what}");
                            let strike = mv.cells[mv.strike];
                            assert_eq!(mv.cell_at(0.0), mv.cells[0], "{what}");
                            assert_ne!(mv.cells[0], strike, "{what}");
                            // Of the ticks it is live for, most show the blow.
                            let live = (0..).map(|i| (i as f32 + 1.0) / 60.0);
                            let live: Vec<f32> =
                                live.take_while(|t| *t <= p.attack_active).collect();
                            let seen = live.iter().filter(|t| mv.cell_at(**t) == strike).count();
                            assert!(seen * 2 > live.len(), "{what}: {seen} of {}", live.len());
                            assert!(mv.length() >= p.attack_time, "{what}");
                            // The effect is at most one picture in, and near the body's middle.
                            assert!(mv.lead <= 1.0 / 18.0 + 1e-3, "{what}");
                            assert!(
                                mv.off.iter().all(|o| o.abs() <= 8.0),
                                "{what}: {:?}",
                                mv.off
                            );
                            assert!(mv.cells.iter().all(|c| *c < m.rows * 6), "{what}");
                        }
                    }
                }
            }
        }
    }

    /// Every class whose combo has steps shows them, and ends it differently.
    #[test]
    fn the_steps_of_a_combo_differ() {
        let s = sheet();
        for (class, m) in drawn(&s) {
            let combo = class.params().combo;
            let pick = |step| {
                m.pick(
                    AnimState::AttackSide,
                    false,
                    Swing::new(step, combo.max(2), false),
                )
            };
            assert_ne!(pick(0), pick(1), "{class:?}");
            if combo > 1 {
                assert_ne!(pick(0), pick(combo - 1), "{class:?}");
            }
        }
    }

    #[test]
    fn packs_hold_what_the_manifest_says() {
        let s = sheet();
        for (class, m) in drawn(&s) {
            let path = format!(
                "{}/../../godot/assets/characters/moves/{}.pack",
                env!("CARGO_MANIFEST_DIR"),
                class_key(class)
            );
            let bytes = std::fs::read(path).unwrap();
            let p = PackIndex::parse(&bytes).unwrap();
            assert_eq!(p.rows, m.rows);
            let (at, len) = p.files["body_01"];
            let png = &bytes[at as usize..(at + len) as usize];
            let px = crate::logic::compose::decode_png(png).unwrap();
            assert_eq!((px.w, px.h), (288, m.rows * 48));
        }
        assert!(PackIndex::parse(b"LBMOVES1\xff\xff\xff\xff").is_none());
        assert!(PackIndex::parse(b"nothing of the kind").is_none());
    }

    #[test]
    fn what_a_class_leaves_out_falls_back() {
        let mv = |c| Move {
            strike: 1,
            cells: vec![c, c + 1],
            secs: vec![0.05, 0.3],
            back: false,
            lead: 0.0,
            off: [0.0; 2],
        };
        let m = ClassMoves {
            rows: 1,
            moves: [("side", 0), ("up", 2), ("down", 4), ("air_side", 6)]
                .map(|(n, c)| (n.to_owned(), mv(c)))
                .into(),
        };
        let first = |a, air, sw| m.pick(a, air, sw).unwrap().cells[0];
        let end = Swing::new(2, 3, false);
        assert!(end.finish && !Swing::new(1, 3, false).finish);
        assert!(!Swing::new(0, 1, false).finish && Swing::new(0, 1, true).finish);
        assert_eq!(first(AnimState::AttackSide, false, end), 0);
        assert_eq!(first(AnimState::AttackSide, true, end), 6);
        assert_eq!(first(AnimState::AttackUp, true, end), 2);
        assert_eq!(first(AnimState::AttackDown, true, end), 4);
        assert_eq!(mv(0).cell_at(0.05), 1);
        assert_eq!(mv(0).cell_at(9.0), 1);
    }

    #[test]
    fn somebody_elses_combo_is_counted() {
        let dagger = Some(WeaponClass::Dagger);
        let mut g = ComboGuess::default();
        let steps: Vec<Swing> = (0..5)
            .map(|i| g.swung(f64::from(i) * 0.22, dagger, false))
            .collect();
        assert_eq!(
            steps.iter().map(|s| s.step).collect::<Vec<_>>(),
            [0, 1, 2, 3, 0]
        );
        assert!(steps[3].finish && !steps[4].finish);
        // After a pause from the start, and a charged blow is an end.
        assert_eq!(g.swung(5.0, dagger, false).step, 0);
        assert!(g.swung(5.2, dagger, true).finish);
        assert_eq!(g.swung(5.4, dagger, false).step, 0);
        // Shots are no swings.
        assert_eq!(
            g.swung(5.5, Some(WeaponClass::Bow), false),
            Swing::default()
        );
    }

    /// Swings closer together than one lasts: the puppet's animation never leaves the attack, yet
    /// each begins when it is told of; one that comes late or never is let go.
    #[test]
    fn swings_wait_for_the_puppet() {
        let c = Some(WeaponClass::Dagger);
        let mut g = ComboGuess::default();
        g.swung(1.0, c, false);
        assert_eq!(g.due(1.02, false), None);
        assert_eq!(g.due(1.05, true).map(|s| s.step), Some(0));
        assert_eq!(g.due(1.2, true), None);
        g.swung(1.22, c, false);
        assert_eq!(g.due(1.23, true).map(|s| s.step), Some(1));
        assert_eq!(g.due(1.3, true), None);
        g.swung(2.0, c, false);
        assert_eq!(g.due(2.5, true), None);
    }
}
