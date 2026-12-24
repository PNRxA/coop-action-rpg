//! Read aloud (Settings -> Access -> Read aloud), engine-free: what a control is called, text made
//! fit for a voice, and which of several things is said when. `nodes::speech` asks the system's
//! voice.

use std::collections::VecDeque;

/// What a focused control is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Role {
    #[default]
    Button,
    Tab,
    Slider,
    Check,
    Edit,
    /// An item slot, a list row: its name says it all.
    Plain,
}

/// A focused control, as read off the screen.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Focus {
    /// The name given to it in code (`nodes::speech::name`): wins over `row` and `text`.
    pub name: String,
    /// The label in front of it in its row.
    pub row: String,
    /// Its own text.
    pub text: String,
    pub role: Role,
    /// A slider's value, a check box's state, what was typed.
    pub value: String,
    /// The open tab, the chosen row.
    pub selected: bool,
    pub disabled: bool,
}

/// Words for buttons that only show a sign. They need the row's label to mean anything.
pub fn sign_word(text: &str) -> Option<&'static str> {
    Some(match text.trim() {
        "<" | "<-" | "<<" => "previous",
        ">" | "->" | ">>" => "next",
        "-" => "less",
        "+" => "more",
        _ => return None,
    })
}

fn has_words(s: &str) -> bool {
    s.chars().any(char::is_alphanumeric)
}

/// What the voice says for a focused control: `Damage taken, 50%, button`. `None`: nothing on it
/// says what it is, which is a bug of that screen (`nodes::speech::name` gives it a name).
pub fn describe(f: &Focus) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    if has_words(&f.name) {
        parts.push(f.name.trim().to_owned());
        // (A name for a button that shows a value: both.)
        if has_words(&f.text) && !f.name.contains(f.text.trim()) {
            parts.push(f.text.trim().to_owned());
        }
    } else {
        let row = has_words(&f.row).then(|| f.row.trim().trim_end_matches(':').to_owned());
        match (row, has_words(&f.text), sign_word(&f.text)) {
            // (A filled field does not show its placeholder.)
            (Some(r), true, _)
                if r.eq_ignore_ascii_case(f.text.trim())
                    || (f.role == Role::Edit && has_words(&f.value)) =>
            {
                parts.push(r);
            }
            (Some(r), true, _) => parts.extend([r, f.text.trim().to_owned()]),
            (Some(r), false, Some(w)) => parts.extend([r, w.to_owned()]),
            (Some(r), false, None) => parts.push(r),
            (None, true, _) => parts.push(f.text.trim().to_owned()),
            (None, false, _) => return None,
        }
    }
    if !f.value.trim().is_empty() {
        parts.push(f.value.trim().to_owned());
    }
    match f.role {
        Role::Button => parts.push("button".to_owned()),
        Role::Tab => parts.push("tab".to_owned()),
        Role::Slider => parts.push("slider".to_owned()),
        Role::Check => {}
        Role::Edit => parts.push("text field".to_owned()),
        Role::Plain => {}
    }
    if f.selected {
        parts.push("selected".to_owned());
    }
    if f.disabled {
        parts.push("not available".to_owned());
    }
    Some(parts.join(", "))
}

/// Makes text from the screen fit for a voice: `[W]` -> `W key` (`W button` with `pad`), `Lv 3` ->
/// `level 3`, `+3` -> `plus 3`, `2/5` -> `2 of 5`, `x3` -> `3 times`, line breaks and arrows ->
/// pauses, no decoration.
pub fn clean(text: &str, pad: bool) -> String {
    let key = if pad { "button" } else { "key" };
    // Keys first: their brackets hold signs of their own (`[LT+X]`, `[-]`).
    let mut s = String::with_capacity(text.len() + 16);
    let mut rest = text;
    while let Some(i) = rest.find('[') {
        s.push_str(&rest[..i]);
        let tail = &rest[i + 1..];
        match tail.find(']') {
            Some(j) if (1..=16).contains(&j) => {
                let inner = &tail[..j];
                let inner = match inner {
                    "-" => "minus".to_owned(),
                    "+" => "plus".to_owned(),
                    "," => "comma".to_owned(),
                    "." => "full stop".to_owned(),
                    "/" => "slash".to_owned(),
                    _ => inner.replace('+', " and ").replace('/', " or "),
                };
                s.push_str(&format!("{inner} {key}"));
                rest = &tail[j + 1..];
            }
            _ => rest = tail,
        }
    }
    s.push_str(rest);
    let s = s.replace("->", ", ").replace(['\n', '|'], ". ");
    let mut out: Vec<String> = Vec::new();
    for w in s.split_whitespace() {
        // Punctuation around a word stays; the signs in it are read.
        let end = w.trim_end_matches([',', '.', ';', ':', '!', '?', ')']);
        let tail = &w[end.len()..];
        let core = end.trim_start_matches('(');
        let number =
            |s: &str| !s.is_empty() && s.chars().next().is_some_and(|c| c.is_ascii_digit());
        let said = if matches!(core, "Lv" | "Lvl") {
            "level".to_owned()
        } else if let Some(n) = core.strip_prefix("Lv").filter(|n| number(n)) {
            format!("level {n}")
        } else if let Some(n) = core.strip_prefix('+').filter(|n| number(n)) {
            format!("plus {n}")
        } else if let Some(n) = core.strip_prefix('-').filter(|n| number(n)) {
            format!("minus {n}")
        } else if let Some(n) = core
            .strip_prefix('x')
            .filter(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()))
        {
            format!("{n} times")
        } else if let Some((a, b)) = core.split_once('/').filter(|(a, b)| number(a) && number(b)) {
            format!("{a} of {b}")
        } else {
            core.chars()
                .map(|c| if c == '_' { ' ' } else { c })
                .filter(|c| !matches!(c, '*' | '~' | '<' | '>' | '#' | '^' | '`' | '"'))
                .collect()
        };
        if core == "/" {
            out.push("or".to_owned());
            continue;
        }
        if !has_words(&said) {
            // A lone sign (a dash, a bullet): a pause.
            if let Some(l) = out.last_mut()
                && !l.ends_with(|c: char| c.is_ascii_punctuation() && c != '%')
            {
                l.push(',');
            }
            continue;
        }
        out.push(format!("{}{}", said.trim(), tail.replace(')', "")));
    }
    let mut s = out.join(" ");
    for (a, b) in [
        ("..", "."),
        (",.", "."),
        (".,", "."),
        (",,", ","),
        (":.", "."),
    ] {
        while s.contains(a) {
            s = s.replace(a, b);
        }
    }
    s.trim_end_matches(',').to_owned()
}

/// What a single character is called: `a`, `capital A`, `question mark`.
pub fn char_name(c: char) -> String {
    const SIGNS: &[(char, &str)] = &[
        (' ', "space"),
        ('.', "full stop"),
        (',', "comma"),
        ('!', "exclamation mark"),
        ('?', "question mark"),
        ('-', "dash"),
        ('_', "underscore"),
        ('\'', "apostrophe"),
        ('"', "quote"),
        (':', "colon"),
        (';', "semicolon"),
        ('(', "open bracket"),
        (')', "close bracket"),
        ('[', "open square bracket"),
        (']', "close square bracket"),
        ('{', "open curly bracket"),
        ('}', "close curly bracket"),
        ('<', "less than"),
        ('>', "greater than"),
        ('/', "slash"),
        ('\\', "backslash"),
        ('|', "bar"),
        ('@', "at"),
        ('#', "hash"),
        ('$', "dollar"),
        ('%', "percent"),
        ('^', "caret"),
        ('&', "and sign"),
        ('*', "star"),
        ('+', "plus"),
        ('=', "equals"),
        ('~', "tilde"),
        ('`', "backtick"),
    ];
    if c.is_uppercase() {
        return format!("capital {c}");
    }
    SIGNS
        .iter()
        .find(|(s, _)| *s == c)
        .map_or_else(|| c.to_string(), |(_, n)| (*n).to_owned())
}

/// How urgent something is to say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Priority {
    /// Nice to know (loot in the feed): dropped when there is more to say.
    Low,
    /// Tips, messages, banners: one after the other.
    Normal,
    /// The control in focus: at once, and only the latest.
    Focus,
    /// What somebody says in a dialogue: cuts off the line before it and the small talk.
    Talk,
    /// Danger, a friend down, a boss: cuts off everything else and is said to its end.
    Important,
}

/// Something to say.
#[derive(Debug, Clone, PartialEq)]
pub struct Saying {
    pub text: String,
    pub priority: Priority,
    /// Seconds it has been waiting.
    waited: f32,
}

/// Waiting texts at once, beyond which the oldest small ones go.
const MAX_WAITING: usize = 6;
/// Unexpectedly long: this many times what a text should take, plus some seconds, and the voice
/// service is taken for dead.
const OVERDUE: (f32, f32) = (3.0, 5.0);
/// The same text again within this time is one text.
const SAME_SECS: f32 = 2.5;
/// Messages that waited longer are old news (never the important ones, nor the control that still
/// has the focus).
const STALE_SECS: f32 = 15.0;
/// Letters a second at normal speed (where the system does not say when it is done).
const LETTERS_PER_SEC: f32 = 15.0;

/// Seconds a voice needs for `text` at `rate` (1 = normal).
pub fn seconds(text: &str, rate: f32) -> f32 {
    0.3 + text.chars().count() as f32 / LETTERS_PER_SEC / rate.max(0.1)
}

/// Whether a voice that is still busy after `since` seconds with a text that should take
/// `expected` will never say that it is done.
pub fn overdue(expected: f32, since: f32) -> bool {
    since > expected * OVERDUE.0 + OVERDUE.1
}

/// What is being said and what waits.
#[derive(Debug, Clone, Default)]
pub struct Queue {
    now: Option<Saying>,
    waiting: VecDeque<Saying>,
    last: String,
    since_last: f32,
    /// What the page says of how something on it stands ([`Queue::say_note`]).
    note: Option<String>,
}

/// What the voice has to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Do {
    /// Say this; first stop what is being said if `interrupt`.
    Speak { text: String, interrupt: bool },
}

impl Queue {
    /// `text` wants to be said. Returns whether it was taken (`false`: just said, or already
    /// waiting).
    pub fn say(&mut self, text: &str, priority: Priority) -> bool {
        if text.is_empty()
            || (self.last == text && self.since_last < SAME_SECS)
            || self.waiting.iter().any(|w| w.text == text)
        {
            return false;
        }
        // Only the latest focus and the latest line of a dialogue count.
        if matches!(priority, Priority::Focus | Priority::Talk) {
            self.waiting.retain(|w| w.priority != priority);
        }
        self.waiting.push_back(Saying {
            text: text.to_owned(),
            priority,
            waited: 0.0,
        });
        while self.waiting.len() > MAX_WAITING {
            // (The oldest of the least urgent.)
            let i = self
                .waiting
                .iter()
                .enumerate()
                .min_by_key(|(_, w)| w.priority)
                .map_or(0, |(i, _)| i);
            self.waiting.remove(i);
        }
        true
    }

    /// How something on the page stands now: in place of what was said of it before, which may not be
    /// true any more, and also if it was the same just now.
    pub fn say_note(&mut self, text: &str) -> bool {
        self.end_note();
        if self.last == text {
            self.last.clear();
        }
        self.note = Some(text.to_owned());
        self.say(text, Priority::Normal)
    }

    /// The page is gone, or says something else: its note is not said any more, nor once more after
    /// what cuts it off.
    pub fn end_note(&mut self) {
        let Some(note) = self.note.take() else {
            return;
        };
        self.waiting.retain(|w| w.text != note);
        if let Some(n) = self.now.as_mut().filter(|n| n.text == note) {
            n.priority = Priority::Low;
        }
    }

    /// The dialogue or sign is closed: nothing of it is said any more. Returns whether the voice
    /// is in the middle of it and has to stop.
    pub fn end_talk(&mut self) -> bool {
        self.waiting.retain(|w| w.priority != Priority::Talk);
        let talking = self
            .now
            .as_ref()
            .is_some_and(|n| n.priority == Priority::Talk);
        if talking {
            self.now = None;
        }
        talking
    }

    /// Nothing has the focus any more: a control that still waits to be read is gone.
    pub fn end_focus(&mut self) {
        self.waiting.retain(|w| w.priority != Priority::Focus);
    }

    /// Silence (the option was turned off).
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Once a frame; `speaking`: the voice is still busy with the last text.
    pub fn tick(&mut self, dt: f32, speaking: bool) -> Option<Do> {
        self.since_last += dt;
        for w in &mut self.waiting {
            w.waited += dt;
        }
        self.waiting.retain(|w| {
            matches!(w.priority, Priority::Important | Priority::Focus) || w.waited < STALE_SECS
        });
        if !speaking {
            self.now = None;
        }
        // The most urgent, the oldest of them.
        let (i, next) = self
            .waiting
            .iter()
            .enumerate()
            .max_by(|(i, a), (j, b)| a.priority.cmp(&b.priority).then(j.cmp(i)))?;
        let interrupt = match &self.now {
            None => false,
            Some(n) => {
                let cuts = next.priority > n.priority
                    || (next.priority == n.priority
                        && matches!(n.priority, Priority::Focus | Priority::Talk));
                // Messages are not worth breaking off a message; focus and danger are.
                if !cuts || next.priority < Priority::Focus {
                    return None;
                }
                true
            }
        };
        let s = self.waiting.remove(i)?;
        // A message cut off by a menu or a danger is said again after it.
        if interrupt
            && let Some(n) = self.now.take()
            && n.priority == Priority::Normal
        {
            self.waiting.push_front(n);
        }
        self.last.clone_from(&s.text);
        self.since_last = 0.0;
        let text = s.text.clone();
        self.now = Some(s);
        Some(Do::Speak { text, interrupt })
    }
}

/// The voice to use of (id, language): an English one, the system's first otherwise.
pub fn pick_voice(voices: &[(String, String)]) -> Option<&str> {
    let lang = |l: &str| l.to_ascii_lowercase().replace('-', "_");
    ["en_us", "en_gb", "en"]
        .iter()
        .find_map(|want| voices.iter().find(|(_, l)| lang(l).starts_with(want)))
        .or_else(|| voices.first())
        .map(|(id, _)| id.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn focus(row: &str, text: &str, role: Role) -> Focus {
        Focus {
            row: row.into(),
            text: text.into(),
            role,
            ..Focus::default()
        }
    }

    #[test]
    fn controls_say_what_they_are() {
        let d = |f: &Focus| describe(f).unwrap();
        assert_eq!(
            d(&focus("Damage taken", "50%", Role::Button)),
            "Damage taken, 50%, button"
        );
        assert_eq!(
            d(&focus("Damage taken", "<", Role::Button)),
            "Damage taken, previous, button"
        );
        assert_eq!(d(&focus("", "Continue", Role::Button)), "Continue, button");
        let tab = Focus {
            selected: true,
            ..focus("", "Audio", Role::Tab)
        };
        assert_eq!(d(&tab), "Audio, tab, selected");
        // An arrow says what its row holds; a field named twice says it once.
        let arrow = Focus {
            value: "50%".into(),
            ..focus("Damage taken", ">", Role::Button)
        };
        assert_eq!(d(&arrow), "Damage taken, next, 50%, button");
        let field = Focus {
            value: "Emric".into(),
            ..focus("Name", "name", Role::Edit)
        };
        assert_eq!(d(&field), "Name, Emric, text field");
        let field = Focus {
            value: "relay".into(),
            ..focus("Server", "ws://127.0.0.1:7777", Role::Edit)
        };
        assert_eq!(d(&field), "Server, relay, text field");
        let slider = Focus {
            value: "80%".into(),
            ..focus("Music", "", Role::Slider)
        };
        assert_eq!(d(&slider), "Music, 80%, slider");
        let off = Focus {
            disabled: true,
            ..focus("", "Craft", Role::Button)
        };
        assert_eq!(d(&off), "Craft, button, not available");
        let named = Focus {
            name: "Weapon: Shortblade".into(),
            role: Role::Plain,
            ..Focus::default()
        };
        assert_eq!(d(&named), "Weapon: Shortblade");
        // A sign with nothing around it means nothing.
        assert_eq!(describe(&focus("", "<", Role::Button)), None);
        assert_eq!(describe(&focus("", "", Role::Button)), None);
    }

    #[test]
    fn text_is_made_for_the_ear() {
        let c = |s: &str| clean(s, false);
        assert_eq!(c("Talk to Wick ([W])"), "Talk to Wick W key");
        assert_eq!(
            clean("[LT+X] Hearthmend", true),
            "LT and X button Hearthmend"
        );
        assert_eq!(c("Lv 3 Shortblade +2"), "level 3 Shortblade plus 2");
        assert_eq!(c("Ember Shard x3, 2/5"), "Ember Shard 3 times, 2 of 5");
        assert_eq!(c("Damage 50%\n-4 defence"), "Damage 50%. minus 4 defence");
        assert_eq!(c("- Talk to *Wick*"), "Talk to Wick");
        assert_eq!(c("Hub -> Hollow"), "Hub, Hollow");
        assert_eq!(c("one_two"), "one two");
        assert_eq!(c("Green / red"), "Green or red");
        assert_eq!(c("---"), "");
    }

    #[test]
    fn every_key_of_the_on_screen_keyboard_has_a_name() {
        for c in '!'..='~' {
            assert!(has_words(&char_name(c)), "{c}");
        }
        assert_eq!(char_name('A'), "capital A");
        assert_eq!(char_name('?'), "question mark");
    }

    #[test]
    fn focus_cuts_off_focus_and_the_latest_counts() {
        let mut q = Queue::default();
        q.say("one", Priority::Focus);
        q.say("two", Priority::Focus);
        let speak = |t: &str, i| {
            Some(Do::Speak {
                text: t.into(),
                interrupt: i,
            })
        };
        assert_eq!(q.tick(0.1, false), speak("two", false));
        assert!(!q.say("two", Priority::Focus), "not twice");
        q.say("three", Priority::Focus);
        assert_eq!(q.tick(0.1, true), speak("three", true));
        assert_eq!(q.tick(0.1, true), None);
    }

    #[test]
    fn important_messages_are_not_lost() {
        let mut q = Queue::default();
        q.say("a tip", Priority::Normal);
        assert!(q.tick(0.1, false).is_some());
        q.say("Odessa is down", Priority::Important);
        let Some(Do::Speak { text, interrupt }) = q.tick(0.1, true) else {
            panic!()
        };
        assert_eq!((text.as_str(), interrupt), ("Odessa is down", true));
        // A menu waits for it, small talk behind that; the tip comes back.
        q.say("Resume, button", Priority::Focus);
        assert_eq!(q.tick(0.1, true), None);
        let mut said = Vec::new();
        for _ in 0..4 {
            if let Some(Do::Speak { text, .. }) = q.tick(0.1, false) {
                said.push(text);
            }
        }
        assert_eq!(said, ["Resume, button", "a tip"]);
        // A flood of loot never drops it.
        q.say("Low health", Priority::Important);
        for i in 0..20 {
            q.say(&format!("loot {i}"), Priority::Low);
        }
        let Some(Do::Speak { text, .. }) = q.tick(0.1, false) else {
            panic!()
        };
        assert_eq!(text, "Low health");
    }

    #[test]
    fn a_closed_dialogue_makes_way_for_the_menu() {
        let mut q = Queue::default();
        q.say("a long sign", Priority::Talk);
        assert!(q.tick(0.1, false).is_some());
        q.say("Paused. Resume, button", Priority::Focus);
        assert_eq!(q.tick(0.1, true), None, "the sign is still open");
        assert!(q.end_talk());
        assert!(!q.end_talk());
        assert!(q.tick(0.1, true).is_some());
        // While it stays open the control waits as long as it takes.
        q.say("a longer sign", Priority::Talk);
        q.say("Settings, button", Priority::Focus);
        assert!(q.tick(0.1, true).is_some());
        for _ in 0..40 {
            assert_eq!(q.tick(1.0, true), None);
        }
        let Some(Do::Speak { text, .. }) = q.tick(0.1, false) else {
            panic!("the control was dropped")
        };
        assert_eq!(text, "Settings, button");
        // Unless it is gone by then.
        q.say("a sign", Priority::Talk);
        assert!(q.tick(0.1, false).is_some());
        q.say("Back, button", Priority::Focus);
        q.end_focus();
        assert_eq!(q.tick(0.1, false), None);
    }

    #[test]
    fn a_note_takes_the_place_of_the_one_before() {
        let speak = |q: &mut Queue| q.tick(0.1, false).map(|Do::Speak { text, .. }| text);
        let mut q = Queue::default();
        q.say_note("they see it");
        assert_eq!(speak(&mut q).as_deref(), Some("they see it"));
        // Ticked in the middle of it: the box cuts it off, and it does not come back.
        q.say_note("nobody sees it");
        q.say("on", Priority::Focus);
        assert_eq!(
            q.tick(0.1, true),
            Some(Do::Speak {
                text: "on".into(),
                interrupt: true
            })
        );
        assert_eq!(speak(&mut q).as_deref(), Some("nobody sees it"));
        assert_eq!(speak(&mut q), None);
        // There and back at once: the last one counts, though it was said just now.
        q.say_note("they see it");
        q.say_note("nobody sees it");
        assert_eq!(speak(&mut q).as_deref(), Some("nobody sees it"));
        assert_eq!(speak(&mut q), None);
        // Another page.
        q.say_note("they see it");
        q.end_note();
        assert_eq!(speak(&mut q), None);
    }

    #[test]
    fn a_flood_of_important_messages_has_an_end() {
        let mut q = Queue::default();
        for i in 0..50 {
            q.say(&format!("{i} is down!"), Priority::Important);
        }
        let mut said = Vec::new();
        while let Some(Do::Speak { text, .. }) = q.tick(0.1, false) {
            said.push(text);
        }
        assert_eq!(said.len(), MAX_WAITING);
        assert_eq!(said.last().unwrap(), "49 is down!");
    }

    #[test]
    fn only_a_dead_voice_is_overdue() {
        let secs = seconds("A line of dialogue, as long as they come here.", 1.0);
        assert!(!overdue(secs, secs * 2.0));
        assert!(overdue(secs, secs * 3.0 + 6.0));
    }

    #[test]
    fn an_english_voice_else_the_first() {
        let v = |l: &[(&str, &str)]| -> Vec<(String, String)> {
            l.iter()
                .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
                .collect()
        };
        assert_eq!(pick_voice(&v(&[("a", "de"), ("b", "en-GB")])), Some("b"));
        assert_eq!(pick_voice(&v(&[("a", "de_DE"), ("b", "fr")])), Some("a"));
        assert_eq!(pick_voice(&[]), None);
    }
}
