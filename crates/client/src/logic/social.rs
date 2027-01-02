//! Social layer rules: the emote catalogue and wheel, chat text clean-up and wrapping for
//! bubbles, and HUD number formatting. Engine-free (see `nodes/game/social.rs`).

/// One emote. `id` goes over the network (`GameEvent::Emote`) and indexes the bubble atlas
/// `assets/ui/emotes.png` (16x16 cells, one row).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmoteDef {
    pub id: u8,
    pub key: &'static str,
    pub name: &'static str,
}

const fn e(id: u8, key: &'static str, name: &'static str) -> EmoteDef {
    EmoteDef { id, key, name }
}

/// Wheel order (clockwise from the top); ids are stable, append new ones.
pub const EMOTES: [EmoteDef; 15] = [
    e(0, "wave", "Wave"),
    e(1, "heart", "Heart"),
    e(2, "laugh", "Laugh"),
    e(3, "cheer", "Cheer"),
    e(4, "thumbs", "Nice!"),
    e(5, "question", "Huh?"),
    e(6, "alert", "Look out!"),
    e(7, "sad", "Sad"),
    e(8, "angry", "Grr"),
    e(9, "sleepy", "Sleepy"),
    // Cosmetics update: emotes that pose the whole body; "photo" calls a group photo.
    e(10, "sit", "Sit"),
    e(11, "lean", "Lean"),
    e(12, "dance", "Dance"),
    e(13, "photo", "Group photo"),
    e(14, "call", "Call companion"),
];

/// Id of the group-photo emote.
pub const EMOTE_PHOTO: u8 = 13;
/// Id of the emote that calls your companion over.
pub const EMOTE_CALL: u8 = 14;

/// The body pose an emote plays (and for how long; `None` = until the player moves).
pub fn emote_pose(id: u8) -> Option<(coop_protocol::AnimState, Option<f32>)> {
    use coop_protocol::AnimState as A;
    Some(match id {
        0 | EMOTE_CALL => (A::Wave, Some(if id == 0 { 2.0 } else { 0.9 })),
        2..=4 => (A::Cheer, Some(1.6)),
        9 | 10 => (A::Sit, None),
        11 => (A::Lean, None),
        12 => (A::Dance, None),
        EMOTE_PHOTO => (A::Cheer, Some(PHOTO_SECS)),
        _ => return None,
    })
}

/// How long everyone holds their pose for a group photo (seconds).
pub const PHOTO_SECS: f32 = 3.0;
/// Players within this distance of the caller join a group photo (px).
pub const PHOTO_RADIUS: f32 = 160.0;

/// Seconds an emote bubble stays up.
pub const EMOTE_SECS: f32 = 2.6;
/// Seconds a chat bubble stays up (plus a little per character).
pub const CHAT_SECS: f32 = 4.0;
pub const CHAT_MAX: usize = 100;
/// Characters per bubble line (5x7 font: 6 px per character).
pub const BUBBLE_COLS: usize = 22;
pub const BUBBLE_LINES: usize = 3;

pub fn emote(id: u8) -> Option<&'static EmoteDef> {
    EMOTES.iter().find(|e| e.id == id)
}

/// Wheel slot for a stick/mouse direction (`y` down), or `None` inside the dead zone. Slot 0
/// is straight up, then clockwise, one per emote.
pub fn wheel_slot(x: f32, y: f32, dead: f32) -> Option<usize> {
    if !(x.is_finite() && y.is_finite()) || (x * x + y * y).sqrt() < dead {
        return None;
    }
    let n = EMOTES.len() as f32;
    // Angle clockwise from up, in 0..TAU.
    let a = x.atan2(-y).rem_euclid(std::f32::consts::TAU);
    let step = std::f32::consts::TAU / n;
    // (A hair less than half: straight down, between two slots of an odd wheel, is the first.)
    Some((((a + step / 2.0 - 1e-4) / step) as usize) % EMOTES.len())
}

/// Offset of wheel slot `i` from the centre, `r` px out (y down).
pub fn wheel_offset(i: usize, r: f32) -> (f32, f32) {
    let a = i as f32 * std::f32::consts::TAU / EMOTES.len() as f32;
    (a.sin() * r, -a.cos() * r)
}

/// Chat text as sent: trimmed, single-line, printable ASCII only (the bitmap font has no
/// other glyphs; anything else becomes `?`), at most [`CHAT_MAX`] characters. `None` if empty.
pub fn clean_chat(text: &str) -> Option<String> {
    let t: String = text
        .trim()
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() || c == ' ' {
                c
            } else if c.is_whitespace() {
                ' '
            } else {
                '?'
            }
        })
        .take(CHAT_MAX)
        .collect();
    let t = t.trim().to_owned();
    (!t.is_empty()).then_some(t)
}

/// [`wrap`] with lines of about one length, so that no word stands alone on the last one.
pub fn wrap_even(text: &str, cols: usize, lines: usize) -> Vec<String> {
    let full = wrap(text, cols, usize::MAX);
    // (Never narrower than a word: `wrap` would split it.)
    let word = text.split_whitespace().map(str::len).max().unwrap_or(0);
    let cols = (word..cols)
        .find(|c| wrap(text, *c, usize::MAX).len() <= full.len())
        .unwrap_or(cols);
    wrap(text, cols, lines)
}

/// Word-wraps for a bubble: at most `lines` lines of `cols` characters (long words are split,
/// overflow ends with `..`).
pub fn wrap(text: &str, cols: usize, lines: usize) -> Vec<String> {
    let cols = cols.max(3);
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut words: std::collections::VecDeque<String> =
        text.split_whitespace().map(str::to_owned).collect();
    while let Some(w) = words.pop_front() {
        if w.len() > cols {
            let (a, b) = w.split_at(cols);
            words.push_front(b.to_owned());
            words.push_front(a.to_owned());
            continue;
        }
        let need = if cur.is_empty() {
            w.len()
        } else {
            cur.len() + 1 + w.len()
        };
        if need <= cols {
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(&w);
        } else {
            out.push(std::mem::take(&mut cur));
            cur = w;
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    if out.len() > lines {
        out.truncate(lines);
        if let Some(last) = out.last_mut() {
            while last.len() + 2 > cols {
                last.pop();
            }
            last.push_str("..");
        }
    }
    out
}

/// Seconds a chat bubble with `text` stays up.
pub fn chat_secs(text: &str) -> f32 {
    CHAT_SECS + (text.len() as f32 * 0.04).min(3.0)
}

/// The level the UI shows for a character (HUD badge, character select, play menu, profile ->
/// nameplates / inspect / party). One place, so it can be re-pointed (e.g. at a derived
/// combat level) without touching the screens.
pub fn shown_level(c: &super::character::Character) -> u16 {
    c.combat_level()
}

/// The progress bar under the HP bar: `(label, current, max)`: the most recently trained
/// skill's XP into its level (a full bar at max level).
pub fn shown_progress(c: &super::character::Character, strip: &Strip) -> (&'static str, u32, u32) {
    let def = shown_skill(c, strip);
    match c.skills.progress(&def.id) {
        (_, 0) => (def.name.as_str(), 1, 1),
        (cur, need) => (def.name.as_str(), cur, need),
    }
}

/// Which skill the HUD strip shows. Every gain takes it, but one made by moving and fighting in
/// general (running, jumping, kindle, allies near: many a second) waits until the last deed has
/// been up for a moment. (A sword fight used to read "Vaulting" from its first to its last blow.)
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Strip {
    skill: Option<String>,
    rank: u8,
    /// Seconds a lesser gain still waits.
    hold: f32,
}

impl Strip {
    pub const HOLD: f32 = 2.0;

    pub fn gain(&mut self, skill: &str, level_up: bool) {
        use super::skills::xp::ids;
        let trickle = matches!(
            skill,
            ids::STRIDE | ids::VAULTING | ids::EMBERLORE | ids::KINSHIP
        );
        let rank = if level_up { 2 } else { u8::from(!trickle) };
        if self.hold > 0.0 && rank < self.rank {
            return;
        }
        self.skill = Some(skill.to_owned());
        self.rank = rank;
        self.hold = if rank > 0 { Self::HOLD } else { 0.0 };
    }

    pub fn tick(&mut self, dt: f32) {
        self.hold = (self.hold - dt).max(0.0);
    }
}

/// The skill named on the HUD: the strip's, else the last one trained, else the wielded weapon's.
pub fn shown_skill(
    c: &super::character::Character,
    strip: &Strip,
) -> &'static super::skills::data::SkillDef {
    let cat = super::skills::skills();
    strip
        .skill
        .as_deref()
        .or(c.skills.last.as_deref())
        .and_then(|id| cat.skill(id))
        .unwrap_or_else(|| {
            cat.weapon_skill(c.wielded().unwrap_or(super::stats::WeaponClass::ShortBlade))
        })
}

/// Compact counter for the HUD: `999`, `12.3k`, `1.2M`.
pub fn compact(n: u32) -> String {
    match n {
        0..=99_999 => n.to_string(),
        100_000..=999_999 => format!("{}k", n / 1000),
        _ => format!("{:.1}M", f64::from(n) / 1_000_000.0),
    }
}

/// The line under the emote wheel. A gamepad has no number row.
pub fn wheel_hint(pad: bool, instrument: &str) -> String {
    let numbers = if pad { "" } else { ", or 1-0" };
    format!("aim + confirm{numbers}   {instrument} instrument")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wheel_names_no_number_keys_to_a_gamepad() {
        assert!(wheel_hint(false, "[Q]").contains("1-0"));
        assert!(!wheel_hint(true, "[Y]").contains("1-0"));
    }

    #[test]
    fn emote_ids_are_unique_and_dense() {
        for (i, e) in EMOTES.iter().enumerate() {
            assert_eq!(usize::from(e.id), i, "ids index the atlas");
            assert_eq!(emote(e.id), Some(e));
        }
        assert!(EMOTES.len() >= 8);
        assert_eq!(emote(200), None);
        // Pose emotes play a body row; the plain bubbles don't.
        assert!(emote_pose(10).is_some_and(|(_, t)| t.is_none()));
        assert!(emote_pose(EMOTE_PHOTO).is_some());
        assert!(emote_pose(1).is_none());
    }

    #[test]
    fn wheel_maps_directions_to_slots() {
        let n = EMOTES.len();
        assert_eq!(wheel_slot(0.0, -1.0, 0.3), Some(0));
        assert_eq!(wheel_slot(0.0, 1.0, 0.3), Some(n / 2));
        assert_eq!(wheel_slot(-0.1, 0.1, 0.3), None);
        assert_eq!(wheel_slot(f32::NAN, 0.0, 0.3), None);
        // Every slot's own direction picks that slot.
        for i in 0..n {
            let (x, y) = wheel_offset(i, 1.0);
            assert_eq!(wheel_slot(x, y, 0.3), Some(i));
        }
    }

    #[test]
    fn chat_cleanup() {
        assert_eq!(clean_chat("   "), None);
        assert_eq!(clean_chat(" hi\tthere\n"), Some("hi there".into()));
        assert_eq!(clean_chat("caf\u{e9}!"), Some("caf?!".into()));
        assert_eq!(clean_chat(&"x".repeat(300)).unwrap().len(), CHAT_MAX);
    }

    #[test]
    fn wrapping() {
        assert_eq!(
            wrap("hello there friend", 11, 3),
            vec!["hello there", "friend"]
        );
        assert_eq!(wrap("abcdefghij", 4, 5), vec!["abcd", "efgh", "ij"]);
        let w = wrap("one two three four five six seven", 9, 2);
        assert_eq!(w.len(), 2);
        assert!(w[1].ends_with(".."));
        assert!(w.iter().all(|l| l.len() <= 9));
        assert!(wrap("", 10, 2).is_empty());
        let w = wrap_even("North is wherever I say it is.", 28, 3);
        assert_eq!(w, vec!["North is wherever", "I say it is."]);
        assert_eq!(wrap_even("abcdefghij kl", 12, 3), vec!["abcdefghij", "kl"]);
        assert_eq!(wrap_even("one two", 28, 3), vec!["one two"]);
        assert!(wrap_even("", 28, 3).is_empty());
        assert!(chat_secs("hi") < chat_secs(&"x".repeat(80)));
    }

    /// The HUD strip is the only sign of a plain XP gain: every gain, however small, moves it.
    #[test]
    fn hud_strip_follows_every_gain() {
        let mut c = super::super::character::Character::default();
        let mut strip = Strip::default();
        let weapon = shown_skill(&c, &strip).id.clone();
        for id in ["stride", "vaulting", "wayfaring", weapon.as_str()] {
            let before = c.skills.progress(id).0;
            assert!(c.add_skill_xp(id, 1).is_none());
            strip.gain(id, false);
            assert_eq!(shown_skill(&c, &strip).id, id);
            let (name, cur, need) = shown_progress(&c, &strip);
            assert_eq!(name, shown_skill(&c, &strip).name);
            assert_eq!(cur, before + 1);
            assert!(need > cur);
        }
    }

    #[test]
    fn hud_strip_is_readable_in_a_fight() {
        let c = super::super::character::Character::default();
        let mut strip = Strip::default();
        let mut now = |gain: &str, up: bool, dt: f32| {
            strip.tick(dt);
            strip.gain(gain, up);
            shown_skill(&c, &strip).id.clone()
        };
        assert_eq!(now("vaulting", false, 0.0), "vaulting");
        // A hit shows at once, and stays through the jumps around it.
        assert_eq!(now("thornblade", false, 0.1), "thornblade");
        assert_eq!(now("vaulting", false, 0.5), "thornblade");
        assert_eq!(now("gleaning", false, 0.1), "gleaning");
        assert_eq!(now("stride", false, 2.1), "stride");
        // A level-up of any skill goes first.
        assert_eq!(now("stride", true, 0.1), "stride");
        assert_eq!(now("thornblade", false, 0.1), "stride");
        assert_eq!(now("thornblade", false, 2.0), "thornblade");
    }

    #[test]
    fn compact_numbers() {
        assert_eq!(compact(0), "0");
        assert_eq!(compact(99_999), "99999");
        assert_eq!(compact(123_456), "123k");
        assert_eq!(compact(2_500_000), "2.5M");
    }
}
