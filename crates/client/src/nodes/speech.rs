//! Read aloud (Settings -> Access -> Read aloud): the control in focus on every screen, dialogue,
//! tips, messages and warnings, spoken with the system's voice (`logic/speech.rs` decides what is
//! said when and makes the text fit for the ear).
//!
//! - [`say`]: anything the game wants said. `notices::log` passes every message through here.
//! - Focus: the [`Speech`] node hears of every focus change of the viewport and reads the control:
//!   its name ([`name`]), else its text, the labels inside it, the label before it in its row. A
//!   focusable control none of this gives a name is an issue of the layout check
//!   (`nodes/ui_check.rs`, `unnamed`).
//! - Names also reach the system's screen reader (`accessibility_name`). While one is running the
//!   menus are left to it; dialogue and messages, which it knows nothing of, are still spoken.
//!
//! Without a voice (no speech service, headless) nothing happens. `--speech-log` writes everything
//! that would be said as `[speech] <kind> | <text>`, whatever the setting and with no voice needed.

use std::cell::{Cell, RefCell};

use godot::classes::display_server::Feature;
use godot::classes::{
    BaseButton, Button, Control, DisplayServer, HBoxContainer, INode, Label, LineEdit, Node, Os,
    Range, RichTextLabel,
};
use godot::prelude::*;

pub use crate::logic::speech::Priority;
use crate::logic::speech::{
    Do, Focus, Queue, Role, clean, describe, overdue, pick_voice, seconds, sign_word,
};

/// Meta of the box with the details of the item in focus ([`details_box`]).
const DETAILS: &str = "speech_details";
/// Meta of a control with an explanation of its own ([`explain`]).
const EXPLAINED: &str = "speech_explained";
/// Meta of a text field with a password behind a `#` ([`has_password`]).
const PASSWORD: &str = "speech_password";
/// Meta of a button that changes a value: what the value is now ([`value`]).
const VALUE: &str = "speech_value";
/// Meta of a screen's heading that does not look like one ([`title`]).
const TITLE: &str = "speech_title";
/// Times in a row the voice service may fail to finish a text before the game gives up on it.
const MAX_HANGS: u32 = 2;
/// Lines of it that are read with the item's name.
const DETAIL_LINES: usize = 4;
/// Seconds after the voice service was started before it is asked for its voices, and between two
/// tries (it starts in the background, and asking too early prints an error).
const PROBE_SECS: [f32; 2] = [0.6, 2.0];

#[derive(Clone, PartialEq)]
enum Voice {
    /// Not asked for yet.
    Unknown,
    /// The service is starting: seconds to wait, tries so far.
    Starting(f32, usize),
    None,
    Id(String),
}

thread_local! {
    static QUEUE: RefCell<Queue> = RefCell::new(Queue::default());
    static VOICE: RefCell<Voice> = const { RefCell::new(Voice::Unknown) };
    static LOG: Cell<Option<bool>> = const { Cell::new(None) };
    /// The control that got the focus last, and the frames until it is read (screens set texts
    /// and fill the details box right after).
    static FOCUSED: Cell<Option<(InstanceId, u8)>> = const { Cell::new(None) };
    /// What was being said is over: the voice stops ([`end_talk`]).
    static HUSH: Cell<bool> = const { Cell::new(false) };
    /// The screen in front was only built anew ([`rebuilt`]).
    static REBUILT: Cell<bool> = const { Cell::new(false) };
}

fn logging() -> bool {
    LOG.with(|c| {
        c.get().unwrap_or_else(|| {
            let on = Os::singleton()
                .get_cmdline_user_args()
                .as_slice()
                .iter()
                .any(|a| a == &GString::from("--speech-log"));
            c.set(Some(on));
            on
        })
    })
}

/// Whether anything is to be said at all.
pub fn on() -> bool {
    super::prefs::speech() || logging()
}

/// Whether this system has a voice for the game (the settings page says so if not). The first call
/// starts the speech service, which takes a moment: ask again while the page is up.
pub fn available() -> bool {
    start();
    VOICE.with(|v| matches!(*v.borrow(), Voice::Id(_)))
}

/// One line on the voice of this system, for the settings.
pub fn voice_line() -> &'static str {
    start();
    VOICE.with(|v| match *v.borrow() {
        Voice::Id(_) => "Says one sentence with your system's voice.",
        Voice::None => "This computer has no voice that the game can use.",
        _ => "Looking for your system's voice.",
    })
}

/// Speaks `text` at once, also while Read aloud is off (to hear what it would be like).
pub fn sample(text: &str) {
    start();
    let id = VOICE.with(|v| match &*v.borrow() {
        Voice::Id(id) => Some(id.clone()),
        _ => None,
    });
    godot_print!("[speech] sample | {text}");
    if let Some(id) = id {
        utter(text, &id, true);
    }
}

fn utter(text: &str, voice: &str, interrupt: bool) {
    let a = super::prefs::access();
    DisplayServer::singleton()
        .tts_speak_ex(text, voice)
        .volume((a.speech_volume * 100.0).round() as i32)
        .rate(f32::from(a.speech_rate) / 100.0)
        .interrupt(interrupt)
        .done();
}

fn start() {
    VOICE.with(|v| {
        let mut v = v.borrow_mut();
        if *v != Voice::Unknown {
            return;
        }
        let ds = DisplayServer::singleton();
        *v = if ds.has_feature(Feature::TEXT_TO_SPEECH) {
            // (Starts the service without asking anything of it.)
            ds.tts_is_speaking();
            Voice::Starting(PROBE_SECS[0], 0)
        } else {
            Voice::None
        };
    });
}

fn probe(dt: f32) {
    VOICE.with(|v| {
        let mut v = v.borrow_mut();
        let Voice::Starting(left, tries) = &mut *v else {
            return;
        };
        *left -= dt;
        if *left > 0.0 {
            return;
        }
        let voices: Vec<(String, String)> = DisplayServer::singleton()
            .tts_get_voices()
            .iter_shared()
            .map(|d| {
                let of = |k: &str| d.get(k).map(|v| v.to_string()).unwrap_or_default();
                (of("id"), of("language"))
            })
            .collect();
        let next = match pick_voice(&voices) {
            Some(id) => Voice::Id(id.to_owned()),
            None if *tries + 1 < PROBE_SECS.len() => {
                Voice::Starting(PROBE_SECS[*tries + 1], *tries + 1)
            }
            None => Voice::None,
        };
        match &next {
            Voice::Id(id) => godot_print!("[speech] voice {id} (of {})", voices.len()),
            Voice::None => godot_print!("[speech] this system has no voice"),
            _ => {}
        }
        *v = next;
    });
}

/// What stands behind a `#` in this field is a password: never read out (nor logged).
pub fn has_password(e: &mut Gd<LineEdit>) {
    e.set_meta(PASSWORD, &true.to_variant());
}

/// `text`, which is or will be in field `e`, as it may be read out.
pub fn readable(e: &Gd<LineEdit>, text: &str) -> String {
    match text.split_once('#') {
        Some((open, _)) if e.has_meta(PASSWORD) => format!("{open}, with a password"),
        _ => text.to_owned(),
    }
}

/// Says `text`; `kind` only names it in the log.
pub fn say_as(kind: &str, text: &str, priority: Priority) {
    if !on() {
        return;
    }
    let pad = super::prefs::prompt_device() == crate::logic::bindings::Device::Gamepad;
    let text = clean(text, pad);
    if QUEUE.with(|q| q.borrow_mut().say(&text, priority)) && logging() {
        godot_print!("[speech] {kind} | {}", super::notices::masked(&text));
    }
}

/// Says how something on this page stands, in place of what was said of it before.
pub fn note(text: &str) {
    if !on() {
        return;
    }
    let pad = super::prefs::prompt_device() == crate::logic::bindings::Device::Gamepad;
    let text = clean(text, pad);
    if QUEUE.with(|q| q.borrow_mut().say_note(&text)) && logging() {
        godot_print!("[speech] note | {}", super::notices::masked(&text));
    }
}

/// Another page: what the last one had to say of itself is not said any more.
pub fn end_note() {
    QUEUE.with(|q| q.borrow_mut().end_note());
}

/// Says `text`.
pub fn say(text: &str, priority: Priority) {
    say_as("say", text, priority);
}

/// The chosen entry of a list that has no focus of its own (dialogue choices, waypoints).
pub fn choice(text: &str) {
    say_as("choice", text, Priority::Talk);
}

/// The dialogue or the sign on screen is closed: what the voice still had to say of it is not said.
pub fn end_talk() {
    if QUEUE.with(|q| q.borrow_mut().end_talk()) {
        HUSH.set(true);
    }
}

/// A message on screen (`notices::log`, which lists the kinds; `chat`: a player's words).
pub fn notice(kind: &str, text: &str) {
    let p = match kind {
        "boss" => Priority::Important,
        // (A friend's fall and the player's own come as messages of the game.)
        "msg" if text.contains("is down!") || text.starts_with("You're down") => {
            Priority::Important
        }
        "feed" | "prompt" => Priority::Low,
        _ => Priority::Normal,
    };
    say_as(kind, text, p);
}

/// Gives a control that shows no words a name: for the voice and for the system's screen reader.
pub fn name<T: Inherits<Control>>(c: &mut Gd<T>, name: &str) {
    c.upcast_mut::<Control>().set_accessibility_name(name);
}

/// What the button `c` changes, as it is now: said with its name, and by itself when a press
/// changed it.
pub fn value(c: &mut Gd<Button>, value: &str) {
    c.set_meta(VALUE, &value.to_variant());
}

/// The screen is built anew because something in it changed by itself (or a button on it did): the
/// control in focus is said again only if it says something else now.
pub fn rebuilt() {
    REBUILT.set(true);
}

/// Marks a label as its screen's title, said when the screen opens (large ones are found without).
pub fn title(l: &mut Gd<Label>) {
    l.set_meta(TITLE, &true.to_variant());
}

/// What `c` does, said after its name in place of the screen's details box.
pub fn explain(c: &mut Gd<Control>, text: &str) {
    c.set_meta(EXPLAINED, &text.to_variant());
}

/// Marks the box that shows the details of whatever is in focus (a text, or a box of labels): its
/// first lines are read too.
pub fn details_box<T: Inherits<Control> + Inherits<godot::classes::Object>>(c: &mut Gd<T>) {
    c.upcast_mut::<Control>()
        .set_meta(DETAILS, &true.to_variant());
}

fn label_text(n: &Gd<Node>) -> Option<String> {
    let l = n.clone().try_cast::<Label>().ok()?;
    if !l.is_visible() {
        return None;
    }
    let t = l.get_text().to_string();
    (!t.trim().is_empty()).then_some(t)
}

/// The words on a button made of parts: the labels inside it, in order.
fn inner_text(n: &Gd<Node>, out: &mut Vec<String>) {
    for c in n.get_children().iter_shared() {
        match label_text(&c) {
            Some(t) => out.push(t),
            None => inner_text(&c, out),
        }
    }
}

/// Which labels name a control.
#[derive(Clone, Copy, PartialEq)]
enum Naming {
    /// The first one of its row (what the row is about).
    Row,
    /// All in front of it in its row: `Skin, Tone 3` for the arrow behind them.
    Before,
    /// The one right in front of it (rows with several sliders).
    Next,
    /// The one right above it in a column.
    Above,
}

/// The words of the labels in front of `c`; headings of a screen don't count in a row.
fn row_label(c: &Gd<Control>, how: Naming) -> String {
    let Some(parent) = c.get_parent() else {
        return String::new();
    };
    if how == Naming::Above {
        let above = c.get_index() - 1;
        return (above >= 0)
            .then(|| parent.get_child(above))
            .flatten()
            .and_then(|n| label_text(&n))
            .unwrap_or_default();
    }
    if parent.clone().try_cast::<HBoxContainer>().is_err() {
        return String::new();
    }
    let mut words: Vec<String> = (0..c.get_index())
        .filter_map(|i| parent.get_child(i))
        .filter(|n| {
            n.clone().try_cast::<Label>().is_ok_and(|l| {
                let look = l.get_theme_type_variation();
                look != "TitleLabel" && look != "HeaderLabel"
            })
        })
        .filter_map(|n| label_text(&n))
        .collect();
    match how {
        Naming::Row => words.truncate(1),
        Naming::Next => {
            words.drain(..words.len().saturating_sub(1));
        }
        _ => {}
    }
    words.join(", ")
}

/// What the row of an arrow (`<`, `+`) holds: the words nearest to it, on either side, that are
/// not the row's first label.
fn row_value(c: &Gd<Control>) -> String {
    let Some(row) = c
        .get_parent()
        .and_then(|p| p.try_cast::<HBoxContainer>().ok())
    else {
        return String::new();
    };
    let me = c.get_index();
    let mut named = false;
    let mut best: Option<(i32, String)> = None;
    for (i, n) in (0..).zip(row.get_children().iter_shared()) {
        let label = label_text(&n);
        if label.is_some() && !named {
            named = true;
            continue;
        }
        let words = label.or_else(|| {
            let b = n.try_cast::<Button>().ok()?;
            b.is_visible().then(|| b.get_text().to_string())
        });
        let far = (i - me).abs();
        if let Some(w) = words
            && w.chars().any(char::is_alphanumeric)
            && best.as_ref().is_none_or(|(d, _)| far < *d)
        {
            best = Some((far, w));
        }
    }
    best.map(|(_, w)| w).unwrap_or_default()
}

/// Reads a control off the screen.
fn read(c: &Gd<Control>) -> Focus {
    let mut f = Focus {
        name: c.get_accessibility_name().to_string(),
        ..Focus::default()
    };
    let look = c.get_theme_type_variation().to_string();
    if let Ok(b) = c.clone().try_cast::<BaseButton>() {
        f.disabled = b.is_disabled();
        if let Ok(b) = b.clone().try_cast::<Button>() {
            f.text = b.get_text().to_string();
        }
        let check = matches!(
            c.get_class().to_string().as_str(),
            "CheckBox" | "CheckButton"
        );
        (f.role, f.selected) = match look.as_str() {
            "TabButton" => (Role::Tab, false),
            "TabButtonActive" => (Role::Tab, true),
            "RowButton" => (Role::Plain, false),
            "RowButtonSelected" => (Role::Plain, true),
            "SlotButton" | "GridSlot" => (Role::Plain, false),
            _ if check => (Role::Check, false),
            _ => (Role::Button, false),
        };
        if check {
            f.value = if b.is_pressed() { "on" } else { "off" }.to_owned();
        } else if c.has_meta(VALUE) {
            f.value = c.get_meta(VALUE).to_string();
        } else if sign_word(&f.text).is_some() {
            f.value = row_value(c);
        }
        if f.name.is_empty() && !f.text.chars().any(char::is_alphanumeric) {
            let mut inner = Vec::new();
            inner_text(&c.clone().upcast(), &mut inner);
            if !inner.is_empty() {
                f.text = inner.join(", ");
            }
        }
    } else if let Ok(e) = c.clone().try_cast::<LineEdit>() {
        f.role = Role::Edit;
        f.disabled = !e.is_editable();
        f.value = readable(&e, &e.get_text().to_string());
        f.text = e.get_placeholder().to_string();
    } else if let Ok(r) = c.clone().try_cast::<Range>() {
        f.role = Role::Slider;
        // As its row shows it (`80%`), else the bare number.
        let shown = c
            .get_parent()
            .and_then(|p| p.get_child(c.get_index() + 1))
            .and_then(|n| label_text(&n));
        f.value = shown.unwrap_or_else(|| format!("{}", (r.get_value() * 100.0).round() / 100.0));
    } else if let Ok(r) = c.clone().try_cast::<RichTextLabel>() {
        // (A box one can scroll.)
        f.role = Role::Plain;
        f.text = r.get_parsed_text().to_string();
    } else {
        f.role = Role::Plain;
        f.text = label_text(&c.clone().upcast()).unwrap_or_default();
    }
    if f.name.is_empty() {
        if f.role != Role::Tab {
            let how = match f.role {
                Role::Slider | Role::Edit => Naming::Next,
                _ if f.text.chars().any(char::is_alphanumeric) || !f.value.is_empty() => {
                    Naming::Row
                }
                _ => Naming::Before,
            };
            f.row = row_label(c, how);
        }
        if describe(&f).is_none() {
            f.text = c.get_tooltip_text().to_string();
        }
        if describe(&f).is_none() || f.role == Role::Edit && f.row.is_empty() {
            f.row = row_label(c, Naming::Above);
        }
    }
    f
}

/// What the voice says for `c`, or nothing if it has no name (the layout check).
pub fn describe_control(c: &Gd<Control>) -> Option<String> {
    describe(&read(c))
}

/// The screen a control belongs to: the topmost control over it.
fn screen_of(c: &Gd<Control>) -> Gd<Node> {
    let mut top: Gd<Node> = c.clone().upcast();
    while let Some(p) = top.get_parent() {
        if p.clone().try_cast::<Control>().is_err() {
            break;
        }
        top = p;
    }
    top
}

/// The first node under `n` for which `f` gives something.
fn find<R>(n: &Gd<Node>, f: &impl Fn(&Gd<Node>) -> Option<R>) -> Option<R> {
    if let Some(r) = f(n) {
        return Some(r);
    }
    n.get_children().iter_shared().find_map(|c| find(&c, f))
}

fn title_of(screen: &Gd<Node>) -> String {
    find(screen, &|n| {
        let l = n.clone().try_cast::<Label>().ok()?;
        let title = n.has_meta(TITLE)
            || l.get_theme_type_variation() == "TitleLabel"
            || l.get_theme_font_size("font_size") >= super::theme::FONT_TITLE;
        (title && l.is_visible_in_tree())
            .then(|| label_text(n))
            .flatten()
    })
    .unwrap_or_default()
}

fn details_of(screen: &Gd<Node>) -> String {
    find(screen, &|n| {
        if !n.has_meta(DETAILS) {
            return None;
        }
        if let Ok(l) = n.clone().try_cast::<Label>() {
            return l.is_visible_in_tree().then(|| l.get_text().to_string());
        }
        if let Ok(rt) = n.clone().try_cast::<RichTextLabel>() {
            return rt
                .is_visible_in_tree()
                .then(|| rt.get_parsed_text().to_string());
        }
        let mut all = Vec::new();
        inner_text(n, &mut all);
        let shown = n.clone().try_cast::<Control>().ok()?.is_visible_in_tree();
        shown.then(|| all.join("\n"))
    })
    .unwrap_or_default()
}

/// Hears the focus change, reads and speaks. Added once by `Game`.
#[derive(GodotClass)]
#[class(base = Node, init)]
pub struct Speech {
    base: Base<Node>,
    /// The control in focus and what was said about it.
    current: Option<InstanceId>,
    said: String,
    /// Its name without its value, and the value.
    named: (String, String),
    /// Title of the screen that was announced.
    title: String,
    /// Seconds without any focus.
    idle: f32,
    /// Seconds the text being said still takes (no voice), and since it began.
    left: f32,
    since: f32,
    /// Seconds that text should take (0 once it is over), and how many in a row the voice never
    /// finished.
    expected: f32,
    hangs: u32,
    was_on: bool,
}

#[godot_api]
impl INode for Speech {
    fn ready(&mut self) {
        self.base_mut()
            .set_process_mode(godot::classes::node::ProcessMode::ALWAYS);
        if let Some(vp) = self.base().get_viewport() {
            vp.signals().gui_focus_changed().connect(|c: Gd<Control>| {
                name_from_row(&c);
                FOCUSED.set(Some((c.instance_id(), 2)));
            });
        }
    }

    fn process(&mut self, delta: f64) {
        let dt = delta as f32;
        probe(dt);
        if !on() {
            if std::mem::take(&mut self.was_on) {
                QUEUE.with(|q| q.borrow_mut().clear());
                self.stop();
            }
            return;
        }
        if !self.was_on {
            self.was_on = true;
            start();
        }
        self.follow_focus(dt);
        if HUSH.take() {
            self.stop();
            (self.left, self.expected) = (0.0, 0.0);
        }
        self.speak(dt);
    }

    fn exit_tree(&mut self) {
        if self.was_on {
            self.stop();
        }
    }
}

/// A control that shows a value or a sign gets its row's label as its name, so that the system's
/// screen reader has it too.
fn name_from_row(c: &Gd<Control>) {
    if !c.get_accessibility_name().is_empty() {
        return;
    }
    let f = read(c);
    let sign = f.role == Role::Button && !f.text.chars().any(char::is_alphanumeric);
    if !f.row.is_empty() && (sign || f.role == Role::Slider) {
        let said = describe(&Focus {
            value: String::new(),
            role: Role::Plain,
            disabled: false,
            ..f
        });
        if let Some(said) = said {
            name(&mut c.clone(), &said);
        }
    }
}

impl Speech {
    fn stop(&self) {
        if VOICE.with(|v| matches!(*v.borrow(), Voice::Id(_))) {
            DisplayServer::singleton().tts_stop();
        }
    }

    fn follow_focus(&mut self, dt: f32) {
        // A screen reader reads the menus itself.
        if !logging() && DisplayServer::singleton().accessibility_screen_reader_active() == 1 {
            FOCUSED.set(None);
            return;
        }
        let mut before_said = String::new();
        if let Some((id, wait)) = FOCUSED.get() {
            if wait > 0 {
                FOCUSED.set(Some((id, wait - 1)));
                return;
            }
            FOCUSED.set(None);
            self.current = Some(id);
            before_said = std::mem::take(&mut self.said);
            if !REBUILT.take() {
                before_said.clear();
            }
        }
        let owner = self
            .current
            .and_then(|id| Gd::<Control>::try_from_instance_id(id).ok())
            .filter(|c| c.is_inside_tree() && c.is_visible_in_tree() && c.has_focus());
        let Some(c) = owner else {
            self.idle += dt;
            // The screens are closed: the next one is announced again.
            if self.idle > 0.3 {
                self.title.clear();
                self.named = Default::default();
                self.current = None;
                QUEUE.with(|q| q.borrow_mut().end_focus());
            }
            return;
        };
        self.idle = 0.0;
        let f = read(&c);
        let Some(text) = describe(&f) else {
            if self.said.is_empty() {
                self.said = "?".to_owned();
                godot_print!("[speech] unnamed focusable control: {}", c.get_path());
                say_as("focus", "a button without a name", Priority::Focus);
            }
            return;
        };
        if text == self.said {
            return;
        }
        if text == before_said {
            self.said = text;
            return;
        }
        if !self.said.is_empty() {
            // The same control says something else now: a slider moved, a letter was typed.
            let v = if f.value.is_empty() { &text } else { &f.value };
            say_as("value", v, Priority::Focus);
            self.said = text;
            self.named.1 = f.value;
            return;
        }
        // The arrow just pressed, on a page built anew: only what it changed.
        let value = f.value.clone();
        let plain = Focus {
            value: String::new(),
            ..f.clone()
        };
        let named = (describe(&plain).unwrap_or_default(), value);
        let before = std::mem::replace(&mut self.named, named);
        if (sign_word(&f.text).is_some() || c.has_meta(VALUE))
            && before.0 == self.named.0
            && before.1 != self.named.1
        {
            say_as("value", &self.named.1, Priority::Focus);
            self.said = text;
            return;
        }
        let screen = screen_of(&c);
        let title = title_of(&screen);
        let mut all = String::new();
        if title != self.title {
            if !title.is_empty() {
                all = format!("{title}. ");
            }
            self.title = title;
        }
        all.push_str(&text);
        if f.role == Role::Plain || f.role == Role::Button {
            let details = if c.has_meta(EXPLAINED) {
                c.get_meta(EXPLAINED).to_string()
            } else {
                details_of(&screen)
            };
            let lines: Vec<String> = details
                .lines()
                .map(|l| l.trim().to_owned())
                .filter(|l| !l.is_empty() && !text.contains(l.as_str()))
                .take(DETAIL_LINES)
                .collect();
            for l in lines {
                all.push_str(". ");
                all.push_str(&l);
            }
        }
        say_as("focus", &all, Priority::Focus);
        self.said = text;
    }

    /// Whether the voice service died in the middle of a text (it never says that it is done). It is
    /// stopped then, so that the rest is said; after a few of these the game does without a voice.
    fn hung(&mut self) -> bool {
        if self.expected <= 0.0 || !overdue(self.expected, self.since) {
            return false;
        }
        self.stop();
        self.expected = 0.0;
        self.hangs += 1;
        godot_print!("[speech] the voice did not finish its text: stopped");
        if self.hangs >= MAX_HANGS {
            godot_print!("[speech] no answer from the voice service: going on without it");
            VOICE.with(|v| *v.borrow_mut() = Voice::None);
        }
        true
    }

    fn speak(&mut self, dt: f32) {
        let voice = VOICE.with(|v| match &*v.borrow() {
            Voice::Id(id) => Some(id.clone()),
            _ => None,
        });
        self.left -= dt;
        self.since += dt;
        // (The service takes a moment to say that it is speaking.)
        let speaking = match &voice {
            Some(_) => self.since < 0.3 || DisplayServer::singleton().tts_is_speaking(),
            None => self.left > 0.0,
        };
        let speaking = if speaking {
            voice.is_none() || !self.hung()
        } else {
            if self.expected > 0.0 {
                (self.expected, self.hangs) = (0.0, 0);
            }
            false
        };
        let next = QUEUE.with(|q| q.borrow_mut().tick(dt, speaking));
        let Some(Do::Speak { text, interrupt }) = next else {
            return;
        };
        self.left = seconds(&text, f32::from(super::prefs::access().speech_rate) / 100.0);
        self.expected = self.left;
        self.since = 0.0;
        if let Some(id) = voice.filter(|_| super::prefs::speech()) {
            utter(&text, &id, interrupt);
        }
    }
}

/// Adds the node under `parent`.
pub fn install(parent: &mut Gd<Node>) {
    let mut n = Speech::new_alloc();
    n.set_name("Speech");
    parent.add_child(&n);
}
