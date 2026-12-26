//! Rebindable input: the table of game actions with their default keyboard and gamepad
//! bindings, the player's current bindings, and the rules for changing them (conflicts swap,
//! required actions never lose their last binding, reset to defaults).
//!
//! Engine-free: keys are Godot physical keycodes (`u32`), gamepad inputs are Godot joypad button
//! indices / axes. `nodes::prefs` applies a [`Bindings`] to Godot's `InputMap` (only for the
//! actions listed in [`ACTIONS`]; other actions in `project.godot` are left alone).
//!
//! **Adding an action** (e.g. ability slots): append an [`ActionDef`] to [`ACTIONS`]. Saved
//! settings without it simply get its defaults, and it shows up on the Controls screen.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Keyboard slots per action (primary, secondary, tertiary).
pub const KEY_SLOTS: usize = 3;
/// Gamepad slots per action.
pub const PAD_SLOTS: usize = 2;

/// One physical input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
pub enum Bind {
    /// Godot physical keycode.
    Key { code: u32 },
    /// Godot `MouseButton` index; goes in the keyboard's slots. Not the left one, which clicks.
    Mouse { button: u8 },
    /// Godot `JoyButton` index.
    Button { index: u8 },
    /// Godot `JoyAxis` index and direction.
    Axis { axis: u8, positive: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Device {
    Keyboard,
    Gamepad,
}

impl Device {
    pub fn slots(self) -> usize {
        match self {
            Device::Keyboard => KEY_SLOTS,
            Device::Gamepad => PAD_SLOTS,
        }
    }
}

impl Bind {
    pub const fn key(code: u32) -> Self {
        Bind::Key { code }
    }
    pub const fn button(index: u8) -> Self {
        Bind::Button { index }
    }
    pub const fn axis(axis: u8, positive: bool) -> Self {
        Bind::Axis { axis, positive }
    }

    pub fn device(self) -> Device {
        match self {
            Bind::Key { .. } | Bind::Mouse { .. } => Device::Keyboard,
            _ => Device::Gamepad,
        }
    }

    /// Short label for a key cap / button glyph.
    pub fn label(self) -> String {
        match self {
            Bind::Key { code } => key_name(code),
            Bind::Mouse { button } => match button {
                2 => "RMB".to_owned(),
                3 => "MMB".to_owned(),
                // (The two at the side are 8 and 9 to the engine, 4 and 5 to people.)
                n => format!("M{}", n.saturating_sub(4)),
            },
            Bind::Button { index } => pad_button_name(index).to_owned(),
            Bind::Axis { axis, positive } => pad_axis_name(axis, positive).to_owned(),
        }
    }
}

/// Godot `Key` codes used here (`KEY_SPECIAL` = 1 << 22).
pub mod keys {
    const S: u32 = 1 << 22;
    pub const ESCAPE: u32 = S | 0x01;
    pub const TAB: u32 = S | 0x02;
    pub const BACKSPACE: u32 = S | 0x04;
    pub const ENTER: u32 = S | 0x05;
    pub const KP_ENTER: u32 = S | 0x06;
    pub const INSERT: u32 = S | 0x07;
    pub const DELETE: u32 = S | 0x08;
    pub const HOME: u32 = S | 0x0D;
    pub const END: u32 = S | 0x0E;
    pub const LEFT: u32 = S | 0x0F;
    pub const UP: u32 = S | 0x10;
    pub const RIGHT: u32 = S | 0x11;
    pub const DOWN: u32 = S | 0x12;
    pub const PAGE_UP: u32 = S | 0x13;
    pub const PAGE_DOWN: u32 = S | 0x14;
    pub const SHIFT: u32 = S | 0x15;
    pub const CTRL: u32 = S | 0x16;
    pub const META: u32 = S | 0x17;
    pub const ALT: u32 = S | 0x18;
    pub const CAPS: u32 = S | 0x19;
    pub const F1: u32 = S | 0x1C;
    pub const F12: u32 = S | 0x27;
    /// The number pad; after its 0 come 1-9.
    pub const KP_MULTIPLY: u32 = S | 0x81;
    pub const KP_DIVIDE: u32 = S | 0x82;
    pub const KP_SUBTRACT: u32 = S | 0x83;
    pub const KP_PERIOD: u32 = S | 0x84;
    pub const KP_ADD: u32 = S | 0x85;
    pub const KP_0: u32 = S | 0x86;
    pub const SPACE: u32 = 32;
    /// The key left of 1 (US layout), and on ISO Mac keyboards.
    pub const QUOTE_LEFT: u32 = 96;
    pub const SECTION: u32 = 167;
    pub const fn ch(c: char) -> u32 {
        c as u32
    }
}

/// Godot `JoyButton` indices.
pub mod pad {
    pub const A: u8 = 0;
    pub const B: u8 = 1;
    pub const X: u8 = 2;
    pub const Y: u8 = 3;
    pub const BACK: u8 = 4;
    pub const GUIDE: u8 = 5;
    pub const START: u8 = 6;
    pub const LSTICK: u8 = 7;
    pub const RSTICK: u8 = 8;
    pub const LB: u8 = 9;
    pub const RB: u8 = 10;
    pub const DUP: u8 = 11;
    pub const DDOWN: u8 = 12;
    pub const DLEFT: u8 = 13;
    pub const DRIGHT: u8 = 14;
    /// Axes.
    pub const LX: u8 = 0;
    pub const LY: u8 = 1;
    pub const RX: u8 = 2;
    pub const RY: u8 = 3;
    pub const LT: u8 = 4;
    pub const RT: u8 = 5;
}

pub fn key_name(code: u32) -> String {
    use keys::*;
    let named = match code {
        ESCAPE => "Esc",
        TAB => "Tab",
        BACKSPACE => "Bksp",
        ENTER | KP_ENTER => "Enter",
        INSERT => "Ins",
        DELETE => "Del",
        HOME => "Home",
        END => "End",
        LEFT => "Left",
        UP => "Up",
        RIGHT => "Right",
        DOWN => "Down",
        PAGE_UP => "PgUp",
        PAGE_DOWN => "PgDn",
        SHIFT => "Shift",
        CTRL => "Ctrl",
        META => "Meta",
        ALT => "Alt",
        CAPS => "Caps",
        SPACE => "Space",
        // The key left of 1, as people call it. (ISO Macs have the section sign there, which
        // the pixel font has no glyph for.)
        QUOTE_LEFT => "~",
        SECTION => "Sect",
        KP_MULTIPLY => "Num*",
        KP_DIVIDE => "Num/",
        KP_SUBTRACT => "Num-",
        KP_PERIOD => "Num.",
        KP_ADD => "Num+",
        _ => "",
    };
    if !named.is_empty() {
        return named.to_owned();
    }
    if (F1..=F12).contains(&code) {
        return format!("F{}", code - F1 + 1);
    }
    if (KP_0..=KP_0 + 9).contains(&code) {
        return format!("Num{}", code - KP_0);
    }
    match char::from_u32(code) {
        Some(c) if c.is_ascii_graphic() => c.to_ascii_uppercase().to_string(),
        _ => format!("#{code}"),
    }
}

pub fn pad_button_name(index: u8) -> &'static str {
    match index {
        pad::A => "A",
        pad::B => "B",
        pad::X => "X",
        pad::Y => "Y",
        pad::BACK => "Back",
        pad::GUIDE => "Home",
        pad::START => "Start",
        pad::LSTICK => "L3",
        pad::RSTICK => "R3",
        pad::LB => "LB",
        pad::RB => "RB",
        pad::DUP => "D-Up",
        pad::DDOWN => "D-Down",
        pad::DLEFT => "D-Left",
        pad::DRIGHT => "D-Right",
        _ => "Btn",
    }
}

pub fn pad_axis_name(axis: u8, positive: bool) -> &'static str {
    match (axis, positive) {
        (0, false) => "LS Left",
        (0, true) => "LS Right",
        (1, false) => "LS Up",
        (1, true) => "LS Down",
        (2, false) => "RS Left",
        (2, true) => "RS Right",
        (3, false) => "RS Up",
        (3, true) => "RS Down",
        (pad::LT, _) => "LT",
        (pad::RT, _) => "RT",
        _ => "Axis",
    }
}

/// A rebindable game action.
#[derive(Debug, Clone, Copy)]
pub struct ActionDef {
    /// Godot input action name.
    pub id: &'static str,
    /// Label on the Controls screen.
    pub label: &'static str,
    /// Must keep at least one binding per device (menus would become unreachable otherwise).
    pub required: bool,
    pub keys: &'static [Bind],
    pub pad: &'static [Bind],
}

const fn act(
    id: &'static str,
    label: &'static str,
    required: bool,
    keys: &'static [Bind],
    pad: &'static [Bind],
) -> ActionDef {
    ActionDef {
        id,
        label,
        required,
        keys,
        pad,
    }
}

use keys::ch;

/// Every rebindable action with its defaults (mirrors `project.godot`'s `[input]` section, plus
/// actions the game adds at runtime). Order = order on the Controls screen.
pub const ACTIONS: &[ActionDef] = &[
    act(
        "move_left",
        "Move left",
        true,
        &[Bind::key(ch('A')), Bind::key(keys::LEFT)],
        &[Bind::axis(pad::LX, false), Bind::button(pad::DLEFT)],
    ),
    act(
        "move_right",
        "Move right",
        true,
        &[Bind::key(ch('D')), Bind::key(keys::RIGHT)],
        &[Bind::axis(pad::LX, true), Bind::button(pad::DRIGHT)],
    ),
    act(
        "move_up",
        "Up / interact",
        true,
        &[Bind::key(ch('W')), Bind::key(keys::UP)],
        &[Bind::axis(pad::LY, false), Bind::button(pad::DUP)],
    ),
    act(
        "move_down",
        "Down",
        true,
        &[Bind::key(ch('S')), Bind::key(keys::DOWN)],
        &[Bind::axis(pad::LY, true), Bind::button(pad::DDOWN)],
    ),
    act(
        "jump",
        "Jump",
        true,
        &[Bind::key(keys::SPACE), Bind::key(ch('Z'))],
        &[Bind::button(pad::A)],
    ),
    act(
        "attack",
        "Attack",
        true,
        &[Bind::key(ch('J')), Bind::key(ch('X'))],
        &[Bind::button(pad::X)],
    ),
    // One press winds the weapon up and lets go by itself when full (`logic/hands.rs`). For
    // everybody who gives it a key; the only way to it while holding Attack repeats swings.
    act("charge", "Charged attack", false, &[], &[]),
    // (For ranged weapons and focuses; on a gamepad the right stick aims and shoots by itself,
    // `game/ranged.rs`.)
    act(
        "aim",
        "Aim (hold)",
        false,
        &[Bind::key(ch('L')), Bind::key(ch('F'))],
        &[],
    ),
    act(
        "dash",
        "Dash",
        false,
        &[
            Bind::key(ch('K')),
            Bind::key(ch('C')),
            Bind::key(keys::SHIFT),
        ],
        &[Bind::button(pad::RB), Bind::axis(pad::RT, true)],
    ),
    act(
        "use_potion",
        "Drink tonic",
        false,
        &[Bind::key(ch('Q'))],
        &[Bind::button(pad::Y)],
    ),
    act(
        "interact",
        "Revive (hold)",
        false,
        &[Bind::key(ch('E'))],
        &[Bind::button(pad::B)],
    ),
    act(
        "ping",
        "Ping",
        false,
        &[Bind::key(ch('G'))],
        &[Bind::button(pad::LB)],
    ),
    act(
        "emote",
        "Emote wheel",
        false,
        &[Bind::key(ch('T'))],
        // LT is the ability modifier.
        &[Bind::button(pad::LSTICK)],
    ),
    // Ability kit (`nodes/game/kit.rs`). On a gamepad the slots are cast with the ability
    // modifier (`layer_default`), so they start without a button of their own.
    act("ability_1", "Ability 1", false, &[Bind::key(ch('1'))], &[]),
    act("ability_2", "Ability 2", false, &[Bind::key(ch('2'))], &[]),
    act("ability_3", "Ability 3", false, &[Bind::key(ch('3'))], &[]),
    act("mend", "Hearthmend", false, &[Bind::key(ch('R'))], &[]),
    act(
        "ability_mod",
        "Ability modifier",
        false,
        &[],
        &[Bind::axis(pad::LT, true)],
    ),
    act("chat", "Chat", false, &[Bind::key(keys::ENTER)], &[]),
    act(
        "inspect",
        "Inspect player",
        false,
        &[Bind::key(ch('V'))],
        &[],
    ),
    act(
        "party",
        "Party (travel, trade)",
        false,
        &[Bind::key(ch('P'))],
        &[],
    ),
    act(
        "inventory",
        "Inventory",
        true,
        &[Bind::key(ch('I')), Bind::key(keys::TAB)],
        &[Bind::button(pad::BACK)],
    ),
    act(
        "world_map",
        "World map",
        false,
        &[Bind::key(ch('M'))],
        &[Bind::button(pad::RSTICK)],
    ),
    act(
        "menu",
        "Pause menu",
        true,
        &[Bind::key(keys::ESCAPE)],
        &[Bind::button(pad::START)],
    ),
    // Instruments (docs/INSTRUMENTS.md). Taking one out is an action of play; on a gamepad it is
    // in the emote wheel. The rest count only with an instrument in hand ([`Set::Music`]), so they
    // share their keys with play.
    act(
        "instrument",
        "Take out instrument",
        false,
        &[Bind::key(ch('N'))],
        &[],
    ),
    // (docs/WEATHER_AND_PHOTOS.md. A gamepad has it in the pause menu.)
    act("photo", "Photo mode", false, &[Bind::key(ch('H'))], &[]),
    act(
        "note_1",
        "Note 1, low row",
        false,
        &[Bind::key(ch('Z'))],
        &[],
    ),
    act(
        "note_2",
        "Note 2, low row",
        false,
        &[Bind::key(ch('X'))],
        &[],
    ),
    act(
        "note_3",
        "Note 3, low row",
        false,
        &[Bind::key(ch('C'))],
        &[],
    ),
    act(
        "note_4",
        "Note 4, low row",
        false,
        &[Bind::key(ch('V'))],
        &[],
    ),
    act(
        "note_5",
        "Note 5, low row",
        false,
        &[Bind::key(ch('B'))],
        &[],
    ),
    act(
        "note_6",
        "Note 6, low row",
        false,
        &[Bind::key(ch('N'))],
        &[],
    ),
    act(
        "note_7",
        "Note 7, low row",
        false,
        &[Bind::key(ch('M'))],
        &[],
    ),
    act(
        "note_8",
        "Note 1, middle row",
        false,
        &[Bind::key(ch('A'))],
        &[],
    ),
    act(
        "note_9",
        "Note 2, middle row",
        false,
        &[Bind::key(ch('S'))],
        &[],
    ),
    act(
        "note_10",
        "Note 3, middle row",
        false,
        &[Bind::key(ch('D'))],
        &[],
    ),
    act(
        "note_11",
        "Note 4, middle row",
        false,
        &[Bind::key(ch('F'))],
        &[],
    ),
    act(
        "note_12",
        "Note 5, middle row",
        false,
        &[Bind::key(ch('G'))],
        &[],
    ),
    act(
        "note_13",
        "Note 6, middle row",
        false,
        &[Bind::key(ch('H'))],
        &[],
    ),
    act(
        "note_14",
        "Note 7, middle row",
        false,
        &[Bind::key(ch('J'))],
        &[],
    ),
    act(
        "note_15",
        "Note 1, high row",
        false,
        &[Bind::key(ch('Q'))],
        &[],
    ),
    act(
        "note_16",
        "Note 2, high row",
        false,
        &[Bind::key(ch('W'))],
        &[],
    ),
    act(
        "note_17",
        "Note 3, high row",
        false,
        &[Bind::key(ch('E'))],
        &[],
    ),
    act(
        "note_18",
        "Note 4, high row",
        false,
        &[Bind::key(ch('R'))],
        &[],
    ),
    act(
        "note_19",
        "Note 5, high row",
        false,
        &[Bind::key(ch('T'))],
        &[],
    ),
    act(
        "note_20",
        "Note 6, high row",
        false,
        &[Bind::key(ch('Y'))],
        &[],
    ),
    act(
        "note_21",
        "Note 7, high row",
        false,
        &[Bind::key(ch('U'))],
        &[],
    ),
    act(
        "note_pad_1",
        "Gamepad note 1",
        false,
        &[],
        &[Bind::button(pad::DDOWN)],
    ),
    act(
        "note_pad_2",
        "Gamepad note 2",
        false,
        &[],
        &[Bind::button(pad::DLEFT)],
    ),
    act(
        "note_pad_3",
        "Gamepad note 3",
        false,
        &[],
        &[Bind::button(pad::DUP)],
    ),
    act(
        "note_pad_4",
        "Gamepad note 4",
        false,
        &[],
        &[Bind::button(pad::DRIGHT)],
    ),
    act(
        "note_pad_5",
        "Gamepad note 5",
        false,
        &[],
        &[Bind::button(pad::A)],
    ),
    act(
        "note_pad_6",
        "Gamepad note 6",
        false,
        &[],
        &[Bind::button(pad::X)],
    ),
    act(
        "note_pad_7",
        "Gamepad note 7",
        false,
        &[],
        &[Bind::button(pad::Y)],
    ),
    act(
        "note_pad_8",
        "Gamepad note 8",
        false,
        &[],
        &[Bind::button(pad::B)],
    ),
    act(
        "music_sharp",
        "Sharp (hold)",
        false,
        &[Bind::key(keys::SPACE)],
        &[Bind::button(pad::RB)],
    ),
    act(
        "music_down",
        "Octave down (hold)",
        false,
        &[],
        &[Bind::axis(pad::LT, true)],
    ),
    act(
        "music_up",
        "Octave up (hold)",
        false,
        &[],
        &[Bind::axis(pad::RT, true)],
    ),
    act(
        "music_scale",
        "Easy / full scale",
        false,
        &[Bind::key(ch('1'))],
        &[Bind::button(pad::RSTICK)],
    ),
    act(
        "music_beat",
        "Shared beat",
        false,
        &[Bind::key(ch('2'))],
        &[Bind::button(pad::LSTICK)],
    ),
    act(
        "music_book",
        "Tune book",
        false,
        &[Bind::key(ch('3')), Bind::key(keys::TAB)],
        &[Bind::button(pad::LB), Bind::button(pad::BACK)],
    ),
    act(
        "music_record",
        "Record a tune",
        false,
        &[Bind::key(ch('4'))],
        &[],
    ),
    // Developer tools (`nodes/dev_input.rs`). Every pad button is taken: a gamepad opens them
    // from the pause menu.
    act(
        "dev_menu",
        "Developer menu",
        false,
        &[Bind::key(keys::F1)],
        &[],
    ),
    act(
        "dev_console",
        "Developer console",
        false,
        &[
            Bind::key(keys::QUOTE_LEFT),
            Bind::key(keys::F1 + 1),
            Bind::key(keys::SECTION),
        ],
        &[],
    ),
];

/// When an action counts. The same input may do one thing in play and another with an instrument
/// in hand; only within a set do bindings get in each other's way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Set {
    Play,
    /// With an instrument out (`nodes/music_input.rs`).
    Music,
}

pub fn set_of(action: &str) -> Set {
    if action.starts_with("note_") || action.starts_with("music_") {
        Set::Music
    } else {
        Set::Play
    }
}

pub fn action_def(id: &str) -> Option<&'static ActionDef> {
    ACTIONS.iter().find(|a| a.id == id)
}

/// What a gamepad input does while the ability modifier is on, whatever it does without it: the
/// face buttons cast by their place.
fn layer_default(action: &str) -> Option<Bind> {
    Some(Bind::button(match action {
        "ability_1" => pad::X,
        "ability_2" => pad::Y,
        "ability_3" => pad::B,
        "mend" => pad::A,
        _ => return None,
    }))
}

/// Bindings of one action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ActionBinds {
    pub keys: [Option<Bind>; KEY_SLOTS],
    pub pad: [Option<Bind>; PAD_SLOTS],
    /// The gamepad input that does it while the ability modifier is on. What else that input does
    /// is muted then. Changed by the layouts only.
    pub layer: Option<Bind>,
}

impl ActionBinds {
    fn from_def(d: &ActionDef) -> Self {
        let mut b = Self::default();
        for (slot, k) in b.keys.iter_mut().zip(d.keys) {
            *slot = Some(*k);
        }
        for (slot, p) in b.pad.iter_mut().zip(d.pad) {
            *slot = Some(*p);
        }
        b.layer = layer_default(d.id);
        b
    }

    pub fn slots(&self, device: Device) -> &[Option<Bind>] {
        match device {
            Device::Keyboard => &self.keys,
            Device::Gamepad => &self.pad,
        }
    }

    fn slots_mut(&mut self, device: Device) -> &mut [Option<Bind>] {
        match device {
            Device::Keyboard => &mut self.keys,
            Device::Gamepad => &mut self.pad,
        }
    }

    /// All bindings (keyboard first).
    pub fn all(&self) -> impl Iterator<Item = Bind> + '_ {
        self.keys.iter().chain(&self.pad).flatten().copied()
    }

    /// First binding for `device`, for prompts.
    pub fn first(&self, device: Device) -> Option<Bind> {
        self.slots(device).iter().flatten().next().copied()
    }
}

/// What [`Bindings::assign`] did besides setting the binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Assigned {
    /// Nothing else changed.
    Plain,
    /// The input was bound to another action; that action got this slot's previous binding
    /// (or lost the input, when the slot was empty).
    Swapped {
        other: &'static str,
        gave: Option<Bind>,
    },
    /// The input was already in another slot of the same action; the two slots swapped.
    Moved,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BindError {
    UnknownAction,
    BadSlot,
    /// The input belongs to the other device (e.g. a key into a gamepad slot).
    WrongDevice,
    /// The input is the last binding of a required action, which would be left unbound.
    WouldUnbind(&'static str),
    /// Reserved inputs that can't be bound to gameplay actions.
    Reserved,
}

impl std::fmt::Display for BindError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BindError::UnknownAction => write!(f, "unknown action"),
            BindError::BadSlot => write!(f, "no such slot"),
            BindError::WrongDevice => write!(f, "wrong device for this column"),
            BindError::WouldUnbind(a) => {
                let label = action_def(a).map_or(*a, |d| d.label);
                write!(f, "'{label}' needs at least one binding")
            }
            BindError::Reserved => write!(f, "that input is reserved"),
        }
    }
}

/// What a prompt for an action shows ([`Bindings::how`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prompt {
    Press(Bind),
    /// Hold the first, press the second.
    Hold(Bind, Bind),
    /// The first opens the world map, the second does it there.
    ViaMap(Bind, Bind),
    /// The first opens the emote wheel, the second does it there.
    ViaWheel(Bind, Bind),
    /// It is in the pause menu, which this opens.
    ViaPause(Bind),
    /// The right stick aims by itself (`nodes/game/ranged.rs`).
    RightStick,
    /// Nothing does it on this device.
    None,
}

impl Prompt {
    /// As text: `[E]`, `[LT+X]`, `[R3 map, then Y]`, `-`.
    pub fn text(self) -> String {
        match self {
            Prompt::Press(b) => format!("[{}]", b.label()),
            Prompt::Hold(a, b) => format!("[{}+{}]", a.label(), b.label()),
            Prompt::ViaMap(a, b) => format!("[{} map, then {}]", a.label(), b.label()),
            Prompt::ViaWheel(a, b) => format!("[{} wheel, then {}]", a.label(), b.label()),
            Prompt::ViaPause(b) => format!("[{} menu]", b.label()),
            Prompt::RightStick => "[right stick]".to_owned(),
            Prompt::None => "-".to_owned(),
        }
    }
}

const MOVES: [&str; 4] = ["move_left", "move_right", "move_up", "move_down"];

/// The player's bindings for every action in [`ACTIONS`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bindings {
    map: BTreeMap<&'static str, ActionBinds>,
}

impl Default for Bindings {
    fn default() -> Self {
        Self {
            map: ACTIONS
                .iter()
                .map(|d| (d.id, ActionBinds::from_def(d)))
                .collect(),
        }
    }
}

impl Bindings {
    pub fn get(&self, action: &str) -> Option<&ActionBinds> {
        self.map.get(action)
    }

    /// The first binding of `action` on `device` (never the other device's).
    pub fn prompt(&self, action: &str, device: Device) -> Option<Bind> {
        self.get(action)?.first(device)
    }

    /// How `action` is done on `device`: its own binding, or on a gamepad one that takes two.
    pub fn how(&self, action: &str, device: Device) -> Prompt {
        if let Some(b) = self.prompt(action, device) {
            return Prompt::Press(b);
        }
        if device == Device::Keyboard {
            return Prompt::None;
        }
        if let (Some(b), Some(hold)) = (self.layer(action), self.prompt("ability_mod", device)) {
            return Prompt::Hold(hold, b);
        }
        // The world map opens the Party window with the tonic's button (`game/travel.rs`).
        if action == "party"
            && let Some(map) = self.prompt("world_map", device)
            && let Some(then) = self.prompt("use_potion", device)
        {
            return Prompt::ViaMap(map, then);
        }
        // The emote wheel takes an instrument out with the tonic's button (`game/social.rs`).
        if action == "instrument"
            && let Some(wheel) = self.prompt("emote", device)
            && let Some(then) = self.prompt("use_potion", device)
        {
            return Prompt::ViaWheel(wheel, then);
        }
        // (No wheel on one half of a gamepad: `game/pause.rs` has a row for it.)
        if action == "instrument"
            && let Some(b) = self.prompt("menu", device)
        {
            return Prompt::ViaPause(b);
        }
        if action == "photo"
            && let Some(b) = self.prompt("menu", device)
        {
            return Prompt::ViaPause(b);
        }
        if action == "aim" && !self.right_stick_moves() {
            return Prompt::RightStick;
        }
        Prompt::None
    }

    /// What puts an instrument away: the pause menu's input, unless it is a note.
    /// (Esc and Start do it as well.)
    pub fn music_away(&self, device: Device) -> Bind {
        self.prompt("menu", device)
            .filter(|b| self.owner(*b, Set::Music).is_none())
            .unwrap_or(match device {
                Device::Keyboard => Bind::key(keys::ESCAPE),
                Device::Gamepad => Bind::button(pad::START),
            })
    }

    /// The gamepad input that does `action` while the ability modifier is on (never the modifier
    /// itself).
    pub fn layer(&self, action: &str) -> Option<Bind> {
        let b = self.get(action)?.layer?;
        let modifier = self.get("ability_mod")?;
        (!modifier.pad.contains(&Some(b))).then_some(b)
    }

    /// Every gamepad binding is on this half of it (`Layout::LeftPad` or `RightPad`), so menus
    /// have to be worked from there as well.
    pub fn pad_half(&self) -> Option<Layout> {
        [Layout::LeftPad, Layout::RightPad].into_iter().find(|l| {
            (self.map.iter())
                // (Notes are never needed in a menu.)
                .filter(|(id, _)| set_of(id) == Set::Play)
                .flat_map(|(_, b)| b.pad.iter().flatten().chain(&b.layer))
                .all(|b| l.on_half(*b))
        })
    }

    /// The buttons that confirm and go back in menus.
    pub fn menu_pad(&self) -> (Bind, Bind) {
        match self.pad_half() {
            Some(Layout::LeftPad) => (Bind::button(pad::LB), Bind::button(pad::BACK)),
            _ => (Bind::button(pad::A), Bind::button(pad::B)),
        }
    }

    /// The buttons for the previous and the next tab.
    pub fn menu_pad_tabs(&self) -> (Bind, Bind) {
        match self.pad_half() {
            Some(Layout::LeftPad) => (Bind::button(pad::LSTICK), Bind::axis(pad::LT, true)),
            Some(_) => (Bind::axis(pad::RT, true), Bind::button(pad::RB)),
            None => (Bind::button(pad::LB), Bind::button(pad::RB)),
        }
    }

    /// No arrow key moves: the keys that do have to work in menus too.
    pub fn moves_without_arrows(&self) -> bool {
        let arrows = [keys::LEFT, keys::RIGHT, keys::UP, keys::DOWN];
        !MOVES.iter().any(|a| {
            self.get(a).is_some_and(|b| {
                (b.keys.iter().flatten())
                    .any(|b| matches!(b, Bind::Key { code } if arrows.contains(code)))
            })
        })
    }

    /// The right stick walks, so it can't aim.
    pub fn right_stick_moves(&self) -> bool {
        MOVES.iter().any(|a| {
            self.get(a).is_some_and(|b| {
                b.pad.iter().flatten().any(|b| {
                    matches!(
                        b,
                        Bind::Axis {
                            axis: pad::RX | pad::RY,
                            ..
                        }
                    )
                })
            })
        })
    }

    /// The modifier moved from `old` to an input that casts with it: what that cast is done with
    /// now is the input the modifier left. One more modifier, or that input casts already: the
    /// cast stays where it is, hidden ([`Self::layer`]) until the modifier leaves its input.
    fn modifier_moved(&mut self, old: Option<Bind>, new: Bind) {
        if old.is_none() || self.map.values().any(|b| b.layer == old) {
            return;
        }
        for b in self.map.values_mut() {
            if b.layer == Some(new) {
                b.layer = old;
            }
        }
    }

    /// Can `action` be done on `device`: by itself, or with a modifier there is?
    fn reachable(&self, action: &str, device: Device) -> bool {
        self.prompt(action, device).is_some()
            || device == Device::Gamepad
                && self.layer(action).is_some()
                && self.prompt("ability_mod", device).is_some()
    }

    /// The first required action that can't be done here, but could be in `before`.
    fn lost_since(&self, before: &Self) -> Option<&'static str> {
        let lost = |id: &str| {
            [Device::Keyboard, Device::Gamepad]
                .into_iter()
                .any(|dev| before.reachable(id, dev) && !self.reachable(id, dev))
        };
        (ACTIONS.iter())
            .find(|d| d.required && lost(d.id))
            .map(|d| d.id)
    }

    /// Which action (and slot) of `set` currently has `bind`.
    pub fn owner(&self, bind: Bind, set: Set) -> Option<(&'static str, usize)> {
        let dev = bind.device();
        let of_set = self.map.iter().filter(|(id, _)| set_of(id) == set);
        of_set.into_iter().find_map(|(id, b)| {
            b.slots(dev)
                .iter()
                .position(|s| *s == Some(bind))
                .map(|i| (*id, i))
        })
    }

    /// Binds `bind` to `action`'s `slot` (of the bind's device). If another action had this
    /// input, it gets this slot's previous binding instead (a swap), unless that would leave a
    /// required action without any binding for the device.
    pub fn assign(&mut self, action: &str, slot: usize, bind: Bind) -> Result<Assigned, BindError> {
        let def = action_def(action).ok_or(BindError::UnknownAction)?;
        let dev = bind.device();
        if slot >= dev.slots() {
            return Err(BindError::BadSlot);
        }
        // Escape always opens the pause menu (so a bad binding can be undone).
        if bind == Bind::key(keys::ESCAPE) && def.id != "menu" {
            return Err(BindError::Reserved);
        }
        let old = self.map[def.id].slots(dev)[slot];
        if old == Some(bind) {
            return Ok(Assigned::Plain);
        }
        let owner = self.owner(bind, set_of(def.id));
        let mut next = self.clone();
        if dev == Device::Gamepad {
            if def.id == "ability_mod" {
                next.modifier_moved(old, bind);
            } else if let (Some(("ability_mod", _)), Some(old)) = (owner, old) {
                // (The modifier gets this slot's button.)
                next.modifier_moved(Some(bind), old);
            }
        }
        // (Within one action this swaps the two slots.)
        if let Some((other, j)) = owner {
            next.slots_mut(other, dev)[j] = old;
        }
        next.slots_mut(def.id, dev)[slot] = Some(bind);
        if let Some(lost) = next.lost_since(self) {
            return Err(BindError::WouldUnbind(lost));
        }
        *self = next;
        Ok(match owner {
            Some((other, _)) if other == def.id => Assigned::Moved,
            Some((other, _)) => Assigned::Swapped { other, gave: old },
            None => Assigned::Plain,
        })
    }

    fn slots_mut(&mut self, action: &str, dev: Device) -> &mut [Option<Bind>] {
        self.map.get_mut(action).expect("action").slots_mut(dev)
    }

    /// Removes a binding (refused for the last way to a required action).
    pub fn clear(&mut self, action: &str, device: Device, slot: usize) -> Result<(), BindError> {
        let def = action_def(action).ok_or(BindError::UnknownAction)?;
        if slot >= device.slots() {
            return Err(BindError::BadSlot);
        }
        let mut next = self.clone();
        next.slots_mut(def.id, device)[slot] = None;
        if let Some(lost) = next.lost_since(self) {
            return Err(BindError::WouldUnbind(lost));
        }
        *self = next;
        Ok(())
    }

    /// Gives `action` its defaults, taken back from whoever has them now. An action that has to
    /// stay reachable gets an input `action` had in return; when there is none it keeps its own,
    /// and `action` goes without that default (without any: it stays as it is on that device).
    pub fn reset_action(&mut self, action: &str) {
        if let Some(d) = action_def(action) {
            self.reset_on(d, Device::Keyboard);
            self.reset_on(d, Device::Gamepad);
        }
    }

    fn reset_on(&mut self, d: &'static ActionDef, dev: Device) {
        let fresh = ActionBinds::from_def(d);
        let old = self.map[d.id].clone();
        let wanted = fresh.slots(dev);
        let mut spare: Vec<Bind> = (old.slots(dev).iter().flatten())
            .filter(|b| !wanted.contains(&Some(**b)))
            .copied()
            .collect();
        let mut next = self.clone();
        next.slots_mut(d.id, dev).fill(None);
        let modifier = d.id == "ability_mod" && dev == Device::Gamepad;
        if modifier && let Some(to) = fresh.pad[0] {
            next.modifier_moved(old.pad[0], to);
        }
        for (slot, bind) in wanted.iter().enumerate() {
            let Some(bind) = *bind else { continue };
            let without = next.clone();
            if let Some((other, j)) = next.owner(bind, set_of(d.id)) {
                next.slots_mut(other, dev)[j] = None;
                next.slots_mut(d.id, dev)[slot] = Some(bind);
                if next.lost_since(self).is_some_and(|l| l != d.id) {
                    let Some(gave) = spare.first().copied() else {
                        next = without;
                        continue;
                    };
                    spare.remove(0);
                    next.slots_mut(other, dev)[j] = Some(gave);
                    if other == "ability_mod" {
                        next.modifier_moved(Some(bind), gave);
                    }
                }
            }
            next.slots_mut(d.id, dev)[slot] = Some(bind);
        }
        if fresh.first(dev).is_some() && next.prompt(d.id, dev).is_none() {
            return;
        }
        if dev == Device::Gamepad {
            next.reset_layer(d.id);
            if modifier {
                // A cast hidden under the modifier goes back to its own button.
                for a in ACTIONS {
                    if next.map[a.id].layer.is_some() && next.layer(a.id).is_none() {
                        next.reset_layer(a.id);
                    }
                }
            }
        }
        if next.lost_since(self).is_none() {
            *self = next;
        }
    }

    /// The default input with the modifier, unless that is taken.
    fn reset_layer(&mut self, action: &'static str) {
        let to = layer_default(action);
        let taken = to.is_some_and(|b| {
            self.map["ability_mod"].pad.contains(&Some(b))
                || (self.map.iter()).any(|(id, a)| *id != action && a.layer == Some(b))
        });
        if !taken {
            self.map.get_mut(action).expect("action").layer = to;
        }
    }

    /// Takes over the bindings `from` has on one device.
    pub fn take_device(&mut self, from: &Bindings, dev: Device) {
        for (id, b) in &from.map {
            let Some(to) = self.map.get_mut(id) else {
                continue;
            };
            match dev {
                Device::Keyboard => to.keys = b.keys,
                Device::Gamepad => (to.pad, to.layer) = (b.pad, b.layer),
            }
        }
    }

    pub fn reset_all(&mut self) {
        *self = Self::default();
    }

    /// Inputs bound to more than one action of a set (empty for any state reachable through the API).
    pub fn duplicates(&self) -> Vec<Bind> {
        let mut seen = std::collections::HashSet::new();
        let mut dup = Vec::new();
        for (id, binds) in &self.map {
            for b in binds.all() {
                if !seen.insert((set_of(id), b)) {
                    dup.push(b);
                }
            }
        }
        dup
    }

    /// JSON object `{ action: { keys: [...], pad: [...] } }` (all actions).
    /// (An input with the modifier is only written when it is not the default, so that files
    /// stay as older versions wrote them; under the modifier itself it is, or reading would take the
    /// file for an old one and move it.)
    pub fn to_json(&self) -> serde_json::Value {
        let mut all = serde_json::Map::new();
        for (id, b) in &self.map {
            let mut v = serde_json::to_value(b).unwrap_or_default();
            let hidden = b.layer.is_some() && self.map["ability_mod"].pad.contains(&b.layer);
            if b.layer == layer_default(id)
                && !hidden
                && let Some(o) = v.as_object_mut()
            {
                o.remove("layer");
            }
            all.insert((*id).to_owned(), v);
        }
        all.into()
    }

    /// Reads saved bindings over the defaults: unknown actions are ignored, missing ones keep
    /// their defaults, a bind in a slot of the wrong device is dropped, and a saved state that
    /// binds one input twice or leaves a required action unbound falls back to defaults for
    /// the affected actions.
    pub fn from_json(v: &serde_json::Value) -> Self {
        let mut out = Self::default();
        let Some(obj) = v.as_object() else {
            return out;
        };
        for d in ACTIONS {
            let Some(saved) = obj.get(d.id).and_then(serde_json::Value::as_object) else {
                continue;
            };
            // Each entry on its own: a bad one is just an empty slot.
            let read = |key: &str, dev: Device, out: &mut [Option<Bind>]| {
                let list = saved.get(key).and_then(serde_json::Value::as_array);
                for (slot, v) in out.iter_mut().zip(list.into_iter().flatten()) {
                    *slot = serde_json::from_value::<Bind>(v.clone())
                        .ok()
                        .filter(|b| b.device() == dev);
                }
            };
            let mut clean = ActionBinds {
                // (Older files have none.)
                layer: match saved.get("layer") {
                    None => layer_default(d.id),
                    Some(v) => serde_json::from_value::<Bind>(v.clone())
                        .ok()
                        .filter(|b| b.device() == Device::Gamepad),
                },
                ..ActionBinds::default()
            };
            read("keys", Device::Keyboard, &mut clean.keys);
            read("pad", Device::Gamepad, &mut clean.pad);
            if d.required
                && (clean.first(Device::Keyboard).is_none()
                    || clean.first(Device::Gamepad).is_none() && clean.layer.is_none())
            {
                continue;
            }
            out.map.insert(d.id, clean);
        }
        // Resolve duplicates: the later action in table order loses the input, and an action
        // newer than the save never takes one the player gave to something else.
        let mut seen = std::collections::HashSet::new();
        let (saved, new): (Vec<&ActionDef>, Vec<&ActionDef>) =
            ACTIONS.iter().partition(|d| obj.contains_key(d.id));
        for d in saved.into_iter().chain(new) {
            let b = out.map.get_mut(d.id).expect("action");
            for dev in [Device::Keyboard, Device::Gamepad] {
                for s in b.slots_mut(dev) {
                    if let Some(x) = *s
                        && !seen.insert((set_of(d.id), x))
                    {
                        *s = None;
                    }
                }
            }
        }
        // Before the casts were part of the bindings they went by the place of the face buttons.
        // With the modifier on one of them, its cast was done with what the button's own action
        // had moved to.
        for d in ACTIONS {
            let new = (obj.get(d.id)).is_none_or(|a| a.get("layer").is_none());
            let Some(face) = layer_default(d.id).filter(|_| new) else {
                continue;
            };
            if !out.map["ability_mod"].pad.contains(&Some(face)) {
                continue;
            }
            let moved = (ACTIONS.iter())
                .find(|a| a.id != "ability_mod" && a.pad.contains(&face))
                .and_then(|a| out.prompt(a.id, Device::Gamepad))
                .filter(|to| {
                    !out.map["ability_mod"].pad.contains(&Some(*to))
                        && !out.map.values().any(|b| b.layer == Some(*to))
                });
            if moved.is_some() {
                out.map.get_mut(d.id).expect("action").layer = moved;
            }
        }
        let mut layers = std::collections::HashSet::new();
        for d in ACTIONS {
            let b = out.map.get_mut(d.id).expect("action");
            if b.layer.is_some_and(|l| !layers.insert(l)) {
                b.layer = None;
            }
        }
        out.repair();
        out
    }

    /// Every required action can be done on both devices afterwards.
    fn repair(&mut self) {
        let lost = |s: &Self, dev| {
            (ACTIONS.iter())
                .filter(|d| d.required && !s.reachable(d.id, dev))
                .map(|d| d.id)
                .collect::<Vec<_>>()
        };
        // Only the modifier is missing: a press of the stick on the half in use, or its default.
        if !lost(self, Device::Gamepad).is_empty()
            && self.prompt("ability_mod", Device::Gamepad).is_none()
        {
            let half = self.pad_half();
            let to = [
                Bind::axis(pad::LT, true),
                Bind::button(pad::LSTICK),
                Bind::button(pad::RSTICK),
            ]
            .into_iter()
            .find(|b| self.owner(*b, Set::Play).is_none() && half.is_none_or(|h| h.on_half(*b)));
            self.slots_mut("ability_mod", Device::Gamepad)[0] = to;
        }
        for dev in [Device::Keyboard, Device::Gamepad] {
            for id in lost(self, dev) {
                self.reset_on(action_def(id).expect("known action"), dev);
            }
            if !lost(self, dev).is_empty() {
                self.take_device(&Self::default(), dev);
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Layouts
// ---------------------------------------------------------------------------------------------

/// Ready-made bindings, among them for playing with one hand.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Layout {
    #[default]
    Standard,
    /// Keyboard, around WASD.
    LeftHand,
    /// Keyboard, around the arrow keys.
    RightHand,
    /// The left half of a gamepad.
    LeftPad,
    /// The right half of a gamepad.
    RightPad,
}

/// One row of a layout: action, its inputs, the gamepad input that does it with the modifier on.
type Row = (&'static str, &'static [Bind], Option<Bind>);

const fn k(c: char) -> Bind {
    Bind::key(c as u32)
}
const fn b(index: u8) -> Bind {
    Bind::button(index)
}

/// Actions missing here have no key. The number row casts; Tab, Shift and Esc as ever.
const LEFT_HAND: &[Row] = &[
    ("move_left", &[k('A')], None),
    ("move_right", &[k('D')], None),
    ("move_up", &[k('W')], None),
    ("move_down", &[k('S')], None),
    ("jump", &[Bind::key(keys::SPACE)], None),
    ("attack", &[k('F')], None),
    ("charge", &[k('R')], None),
    ("aim", &[k('C')], None),
    (
        "dash",
        &[Bind::key(keys::SHIFT), Bind::key(keys::CAPS)],
        None,
    ),
    ("use_potion", &[k('Q')], None),
    ("interact", &[k('E')], None),
    ("ping", &[k('G')], None),
    ("emote", &[k('T')], None),
    ("ability_1", &[k('1')], None),
    ("ability_2", &[k('2')], None),
    ("ability_3", &[k('3')], None),
    ("mend", &[k('4')], None),
    ("chat", &[k('V')], None),
    ("inspect", &[k('5')], None),
    ("party", &[k('X')], None),
    ("inventory", &[Bind::key(keys::TAB)], None),
    ("world_map", &[k('Z')], None),
    ("menu", &[Bind::key(keys::ESCAPE)], None),
    ("dev_menu", &[Bind::key(keys::F1)], None),
    ("dev_console", &[Bind::key(keys::QUOTE_LEFT)], None),
    ("instrument", &[k('B')], None),
    // Five neighbours a row: the five notes of the easy scale.
    ("note_1", &[k('Z')], None),
    ("note_2", &[k('X')], None),
    ("note_3", &[k('C')], None),
    ("note_4", &[k('V')], None),
    ("note_5", &[k('B')], None),
    ("note_8", &[k('A')], None),
    ("note_9", &[k('S')], None),
    ("note_10", &[k('D')], None),
    ("note_11", &[k('F')], None),
    ("note_12", &[k('G')], None),
    ("note_15", &[k('Q')], None),
    ("note_16", &[k('W')], None),
    ("note_17", &[k('E')], None),
    ("note_18", &[k('R')], None),
    ("note_19", &[k('T')], None),
    ("music_sharp", &[Bind::key(keys::SPACE)], None),
    ("music_scale", &[k('1')], None),
    ("music_beat", &[k('2')], None),
    ("music_book", &[k('3'), Bind::key(keys::TAB)], None),
    ("music_record", &[k('4')], None),
];

/// No right Shift: a key's place alone doesn't tell the two apart. The number pad is a second way
/// to what is pressed most (small keyboards have none).
const RIGHT_HAND: &[Row] = &[
    ("move_left", &[Bind::key(keys::LEFT)], None),
    ("move_right", &[Bind::key(keys::RIGHT)], None),
    ("move_up", &[Bind::key(keys::UP)], None),
    ("move_down", &[Bind::key(keys::DOWN)], None),
    ("jump", &[k('/'), Bind::key(keys::KP_0)], None),
    ("attack", &[k('.'), Bind::key(keys::KP_PERIOD)], None),
    ("charge", &[k(';'), Bind::key(keys::KP_0 + 3)], None),
    ("aim", &[k('L'), Bind::key(keys::KP_0 + 2)], None),
    ("dash", &[k(','), Bind::key(keys::KP_0 + 1)], None),
    ("use_potion", &[k('\''), Bind::key(keys::DELETE)], None),
    ("interact", &[k('-'), Bind::key(keys::END)], None),
    ("ping", &[k('O')], None),
    ("emote", &[k('K')], None),
    ("ability_1", &[k('['), Bind::key(keys::KP_0 + 4)], None),
    ("ability_2", &[k(']'), Bind::key(keys::KP_0 + 5)], None),
    ("ability_3", &[k('\\'), Bind::key(keys::KP_0 + 6)], None),
    ("mend", &[k('='), Bind::key(keys::KP_0 + 7)], None),
    ("chat", &[Bind::key(keys::ENTER)], None),
    ("inspect", &[k('J')], None),
    ("party", &[k('P')], None),
    ("inventory", &[k('I'), Bind::key(keys::HOME)], None),
    ("world_map", &[k('M'), Bind::key(keys::INSERT)], None),
    // (Esc stays: it is how anybody gets out of anything.)
    (
        "menu",
        &[Bind::key(keys::BACKSPACE), Bind::key(keys::ESCAPE)],
        None,
    ),
    ("dev_menu", &[Bind::key(keys::F12)], None),
    ("dev_console", &[], None),
    ("instrument", &[k('N')], None),
    ("photo", &[k('H')], None),
    ("note_1", &[k('N')], None),
    ("note_2", &[k('M')], None),
    ("note_3", &[k(',')], None),
    ("note_4", &[k('.')], None),
    ("note_5", &[k('/')], None),
    ("note_8", &[k('H')], None),
    ("note_9", &[k('J')], None),
    ("note_10", &[k('K')], None),
    ("note_11", &[k('L')], None),
    ("note_12", &[k(';')], None),
    ("note_15", &[k('Y')], None),
    ("note_16", &[k('U')], None),
    ("note_17", &[k('I')], None),
    ("note_18", &[k('O')], None),
    ("note_19", &[k('P')], None),
    ("music_sharp", &[k('\'')], None),
    ("music_scale", &[k('[')], None),
    ("music_beat", &[k(']')], None),
    ("music_book", &[k('\\')], None),
    ("music_record", &[k('=')], None),
];

/// Eight buttons are too few: a press of the stick is the modifier, and each of the other seven
/// does a second thing after it. The D-pad casts as the face buttons do.
const LEFT_PAD: &[Row] = &[
    ("move_left", &[Bind::axis(pad::LX, false)], None),
    ("move_right", &[Bind::axis(pad::LX, true)], None),
    ("move_up", &[Bind::axis(pad::LY, false)], None),
    ("move_down", &[Bind::axis(pad::LY, true)], None),
    ("jump", &[b(pad::LB)], None),
    ("attack", &[Bind::axis(pad::LT, true)], None),
    ("dash", &[b(pad::DRIGHT)], None),
    ("use_potion", &[b(pad::DUP)], None),
    ("interact", &[b(pad::DLEFT)], None),
    ("charge", &[b(pad::DDOWN)], None),
    ("ability_mod", &[b(pad::LSTICK)], None),
    ("menu", &[b(pad::BACK)], None),
    ("ability_1", &[], Some(b(pad::DLEFT))),
    ("ability_2", &[], Some(b(pad::DUP))),
    ("ability_3", &[], Some(b(pad::DRIGHT))),
    ("mend", &[], Some(b(pad::DDOWN))),
    ("ping", &[], Some(b(pad::LB))),
    ("world_map", &[], Some(Bind::axis(pad::LT, true))),
    ("inventory", &[], Some(b(pad::BACK))),
    // Six notes upwards; the stick does the rest. (An instrument comes out of the pause menu.)
    ("note_pad_1", &[b(pad::DDOWN)], None),
    ("note_pad_2", &[b(pad::DLEFT)], None),
    ("note_pad_3", &[b(pad::DUP)], None),
    ("note_pad_4", &[b(pad::DRIGHT)], None),
    ("note_pad_5", &[b(pad::LB)], None),
    ("note_pad_6", &[Bind::axis(pad::LT, true)], None),
    ("music_up", &[Bind::axis(pad::LY, false)], None),
    ("music_down", &[Bind::axis(pad::LY, true)], None),
    ("music_beat", &[Bind::axis(pad::LX, false)], None),
    ("music_scale", &[Bind::axis(pad::LX, true)], None),
    ("music_book", &[b(pad::LSTICK)], None),
];

const RIGHT_PAD: &[Row] = &[
    ("move_left", &[Bind::axis(pad::RX, false)], None),
    ("move_right", &[Bind::axis(pad::RX, true)], None),
    ("move_up", &[Bind::axis(pad::RY, false)], None),
    ("move_down", &[Bind::axis(pad::RY, true)], None),
    ("jump", &[b(pad::A)], None),
    ("attack", &[b(pad::X)], None),
    ("dash", &[b(pad::RB)], None),
    ("use_potion", &[b(pad::Y)], None),
    ("interact", &[b(pad::B)], None),
    ("charge", &[Bind::axis(pad::RT, true)], None),
    ("ability_mod", &[b(pad::RSTICK)], None),
    ("menu", &[b(pad::START)], None),
    ("ability_1", &[], Some(b(pad::X))),
    ("ability_2", &[], Some(b(pad::Y))),
    ("ability_3", &[], Some(b(pad::B))),
    ("mend", &[], Some(b(pad::A))),
    ("ping", &[], Some(b(pad::RB))),
    ("world_map", &[], Some(Bind::axis(pad::RT, true))),
    ("inventory", &[], Some(b(pad::START))),
    // Six notes upwards; the stick does the rest. (An instrument comes out of the pause menu.)
    ("note_pad_1", &[b(pad::A)], None),
    ("note_pad_2", &[b(pad::X)], None),
    ("note_pad_3", &[b(pad::Y)], None),
    ("note_pad_4", &[b(pad::B)], None),
    ("note_pad_5", &[b(pad::RB)], None),
    ("note_pad_6", &[Bind::axis(pad::RT, true)], None),
    ("music_up", &[Bind::axis(pad::RY, false)], None),
    ("music_down", &[Bind::axis(pad::RY, true)], None),
    ("music_beat", &[Bind::axis(pad::RX, false)], None),
    ("music_scale", &[Bind::axis(pad::RX, true)], None),
    ("music_book", &[b(pad::RSTICK)], None),
];

impl Layout {
    pub const ALL: [Layout; 5] = [
        Layout::Standard,
        Layout::LeftHand,
        Layout::RightHand,
        Layout::LeftPad,
        Layout::RightPad,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Layout::Standard => "Standard",
            Layout::LeftHand => "Left hand (keys)",
            Layout::RightHand => "Right hand (keys)",
            Layout::LeftPad => "Left half (gamepad)",
            Layout::RightPad => "Right half (gamepad)",
        }
    }

    pub fn help(self) -> &'static str {
        match self {
            Layout::Standard => "Two hands, on the keyboard or a gamepad.",
            Layout::LeftHand => "Everything around WASD, with taps in place of holds.",
            Layout::RightHand => "Everything around the arrow keys, with taps in place of holds.",
            Layout::LeftPad => {
                "Left stick, D-pad, LB, LT, Back. Press the stick, then a button, for its second use."
            }
            Layout::RightPad => {
                "Right stick, A B X Y, RB, RT, Start. Press the stick, then a button, for its second use."
            }
        }
    }

    /// The device whose bindings it sets (`None`: both).
    pub fn device(self) -> Option<Device> {
        match self {
            Layout::Standard => None,
            Layout::LeftHand | Layout::RightHand => Some(Device::Keyboard),
            Layout::LeftPad | Layout::RightPad => Some(Device::Gamepad),
        }
    }

    /// Is this input on the layout's half of a gamepad?
    fn on_half(self, b: Bind) -> bool {
        match (self, b) {
            (Layout::LeftPad, Bind::Button { index }) => {
                matches!(
                    index,
                    pad::BACK | pad::LSTICK | pad::LB | pad::DUP..=pad::DRIGHT
                )
            }
            (Layout::LeftPad, Bind::Axis { axis, .. }) => {
                matches!(axis, pad::LX | pad::LY | pad::LT)
            }
            (Layout::RightPad, Bind::Button { index }) => {
                matches!(index, pad::A..=pad::Y | pad::START | pad::RSTICK | pad::RB)
            }
            (Layout::RightPad, Bind::Axis { axis, .. }) => {
                matches!(axis, pad::RX | pad::RY | pad::RT)
            }
            _ => false,
        }
    }

    fn rows(self) -> &'static [Row] {
        match self {
            Layout::Standard => &[],
            Layout::LeftHand => LEFT_HAND,
            Layout::RightHand => RIGHT_HAND,
            Layout::LeftPad => LEFT_PAD,
            Layout::RightPad => RIGHT_PAD,
        }
    }

    /// Replaces the bindings of the layout's device (Standard: of both) and leaves the other
    /// device alone.
    pub fn apply(self, to: &mut Bindings) {
        match self.device() {
            Some(dev) => self.apply_on(to, dev),
            None => to.reset_all(),
        }
    }

    /// The same for one device: Standard on the keyboard only, say. A layout of the other device
    /// changes nothing.
    pub fn apply_on(self, to: &mut Bindings, dev: Device) {
        if self.device().is_some_and(|d| d != dev) {
            return;
        }
        for d in ACTIONS {
            let new = if self == Layout::Standard {
                ActionBinds::from_def(d)
            } else {
                let mut new = ActionBinds::default();
                if let Some((_, binds, layer)) = self.rows().iter().find(|r| r.0 == d.id) {
                    for (slot, b) in new.slots_mut(dev).iter_mut().zip(*binds) {
                        *slot = Some(*b);
                    }
                    new.layer = *layer;
                }
                new
            };
            let old = to.map.get_mut(d.id).expect("action");
            match dev {
                Device::Keyboard => old.keys = new.keys,
                Device::Gamepad => (old.pad, old.layer) = (new.pad, new.layer),
            }
        }
    }

    /// The layout in use on `dev` (`None`: the player's own bindings).
    pub fn current_on(of: &Bindings, dev: Device) -> Option<Layout> {
        Self::ALL
            .into_iter()
            .filter(|l| l.device().is_none_or(|d| d == dev))
            .find(|l| {
                let mut with = of.clone();
                l.apply_on(&mut with, dev);
                with == *of
            })
    }

    /// The layout in use. With one on each device, the keyboard's.
    pub fn current(of: &Bindings) -> Option<Layout> {
        let on = |d| Self::current_on(of, d);
        match (on(Device::Keyboard)?, on(Device::Gamepad)?) {
            (Layout::Standard, pad) => Some(pad),
            (keys, _) => Some(keys),
        }
    }

    /// Turns on what a one-handed layout needs: taps in place of holds, running on by itself.
    /// Standard leaves these as they are.
    pub fn settings(self, s: &mut super::prefs::Settings) {
        if self != Layout::Standard
            && let Some(p) = super::access::PRESETS.iter().find(|p| p.id == "hands")
        {
            (p.on)(s);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_have_no_duplicates_and_every_required_action_is_bound() {
        let b = Bindings::default();
        assert!(b.duplicates().is_empty(), "{:?}", b.duplicates());
        for d in ACTIONS.iter().filter(|d| d.required) {
            let a = b.get(d.id).unwrap();
            assert!(a.first(Device::Keyboard).is_some(), "{}", d.id);
            assert!(a.first(Device::Gamepad).is_some(), "{}", d.id);
        }
        assert_eq!(
            b.prompt("use_potion", Device::Keyboard).unwrap().label(),
            "Q"
        );
        assert_eq!(
            b.prompt("use_potion", Device::Gamepad).unwrap().label(),
            "Y"
        );
        // No gamepad binding: never the keyboard's.
        assert_eq!(b.prompt("chat", Device::Gamepad), None);
    }

    fn inputs(p: Prompt) -> Vec<Bind> {
        match p {
            Prompt::Press(b) | Prompt::ViaPause(b) => vec![b],
            Prompt::Hold(a, b) | Prompt::ViaMap(a, b) | Prompt::ViaWheel(a, b) => vec![a, b],
            Prompt::RightStick | Prompt::None => Vec::new(),
        }
    }

    #[test]
    fn prompts_name_only_inputs_of_their_device() {
        let mut few = Bindings::default();
        // As much unbound as the settings allow.
        for d in ACTIONS {
            for dev in [Device::Keyboard, Device::Gamepad] {
                for slot in 0..dev.slots() {
                    let _ = few.clear(d.id, dev, slot);
                }
            }
        }
        for b in [Bindings::default(), few] {
            for d in ACTIONS {
                for dev in [Device::Keyboard, Device::Gamepad] {
                    let p = b.how(d.id, dev);
                    let text = p.text();
                    assert!(
                        inputs(p).iter().all(|i| i.device() == dev),
                        "{}: {text}",
                        d.id
                    );
                    assert!(!text.contains(d.id), "{}: {text}", d.id);
                    assert!(!text.is_empty() && !text.contains('_'), "{}: {text}", d.id);
                    if dev == Device::Keyboard {
                        assert_ne!(p, Prompt::RightStick, "{}", d.id);
                    }
                }
            }
        }
    }

    #[test]
    fn gamepad_prompts_for_actions_without_a_button_of_their_own() {
        let mut b = Bindings::default();
        let text = |b: &Bindings, a: &str| b.how(a, Device::Gamepad).text();
        for (a, t) in [
            ("ability_1", "[LT+X]"),
            ("ability_2", "[LT+Y]"),
            ("ability_3", "[LT+B]"),
            ("mend", "[LT+A]"),
            ("party", "[R3 map, then Y]"),
            ("aim", "[right stick]"),
            ("inspect", "-"),
            ("chat", "-"),
            ("dev_menu", "-"),
            ("photo", "[Start menu]"),
        ] {
            assert_eq!(text(&b, a), t, "{a}");
        }
        assert_eq!(text(&b, "instrument"), "[L3 wheel, then Y]");
        assert_eq!(b.how("mend", Device::Keyboard).text(), "[R]");
        assert_eq!(b.how("ability_mod", Device::Keyboard).text(), "-");
        // Rebinding: another modifier, another map button, a button of its own.
        b.assign("ability_mod", 0, Bind::button(pad::LB)).unwrap();
        b.assign("world_map", 0, Bind::button(pad::DLEFT)).unwrap();
        b.assign("inspect", 0, Bind::button(pad::GUIDE)).unwrap();
        b.assign("ability_2", 0, Bind::button(pad::RSTICK)).unwrap();
        assert_eq!(text(&b, "ability_1"), "[LB+X]");
        assert_eq!(text(&b, "ability_2"), "[R3]");
        assert_eq!(text(&b, "party"), "[D-Left map, then Y]");
        assert_eq!(text(&b, "inspect"), "[Home]");
        b.clear("ability_mod", Device::Gamepad, 0).unwrap();
        b.clear("world_map", Device::Gamepad, 0).unwrap();
        assert_eq!(text(&b, "mend"), "-");
        assert_eq!(text(&b, "party"), "-");
    }

    #[test]
    fn conflicting_assignment_swaps() {
        let mut b = Bindings::default();
        // Bind the tonic to G (the ping key): ping gets Q.
        let r = b.assign("use_potion", 0, Bind::key(ch('G'))).unwrap();
        assert_eq!(
            r,
            Assigned::Swapped {
                other: "ping",
                gave: Some(Bind::key(ch('Q')))
            }
        );
        assert_eq!(
            b.get("use_potion").unwrap().keys[0],
            Some(Bind::key(ch('G')))
        );
        assert_eq!(b.get("ping").unwrap().keys[0], Some(Bind::key(ch('Q'))));
        assert!(b.duplicates().is_empty());
    }

    /// Notes share their keys with play, and changing one set leaves the other alone.
    #[test]
    fn note_keys_and_play_keys_do_not_get_in_each_others_way() {
        let mut b = Bindings::default();
        assert!(b.duplicates().is_empty());
        let slash = b.get("attack").unwrap().clone();
        assert_eq!(b.get("note_14").unwrap().keys[0], Some(Bind::key(ch('J'))));
        assert_eq!(slash.keys[0], Some(Bind::key(ch('J'))));
        // A note onto another note's key: they swap, the slash keeps its J.
        let r = b.assign("note_1", 0, Bind::key(ch('J'))).unwrap();
        assert!(matches!(
            r,
            Assigned::Swapped {
                other: "note_14",
                ..
            }
        ));
        assert_eq!(b.get("attack").unwrap(), &slash);
        // A play key onto a note's key takes nothing from the note.
        b.assign("ping", 0, Bind::key(ch('Y'))).unwrap();
        assert_eq!(b.get("note_20").unwrap().keys[0], Some(Bind::key(ch('Y'))));
        assert!(b.duplicates().is_empty());
        let again = Bindings::from_json(&b.to_json());
        assert_eq!(again, b);
        // Taking an instrument out is an action of play.
        assert_eq!(set_of("instrument"), Set::Play);
        b.reset_action("note_1");
        assert_eq!(b.get("attack").unwrap(), &slash);
    }

    /// Settings from before the instruments: their keys are there, and none is taken from play.
    #[test]
    fn old_settings_get_the_note_keys() {
        let mut old = Bindings::default().to_json();
        let m = old.as_object_mut().unwrap();
        m.retain(|k, _| set_of(k) == Set::Play && k != "instrument");
        assert_eq!(Bindings::from_json(&old), Bindings::default());
    }

    #[test]
    fn assigning_into_an_empty_slot_takes_the_input_away() {
        let mut b = Bindings::default();
        // dash slot 2 is Shift; bind ping's G into tonic's empty 2nd slot.
        let r = b.assign("use_potion", 1, Bind::key(ch('G'))).unwrap();
        assert_eq!(
            r,
            Assigned::Swapped {
                other: "ping",
                gave: None
            }
        );
        assert_eq!(b.get("ping").unwrap().first(Device::Keyboard), None);
        assert!(b.duplicates().is_empty());
    }

    #[test]
    fn required_actions_keep_a_binding() {
        let mut b = Bindings::default();
        // Menu has only Esc; Esc is reserved for it anyway.
        assert_eq!(
            b.assign("jump", 2, Bind::key(keys::ESCAPE)),
            Err(BindError::Reserved)
        );
        assert_eq!(
            b.clear("menu", Device::Keyboard, 0),
            Err(BindError::WouldUnbind("menu"))
        );
        // Start is menu's only pad binding: moving it into an empty slot elsewhere is refused.
        assert_eq!(
            b.assign("ping", 1, Bind::button(pad::START)),
            Err(BindError::WouldUnbind("menu"))
        );
        // ...but swapping it for another binding is fine.
        assert!(b.assign("ping", 0, Bind::button(pad::START)).is_ok());
        assert_eq!(b.get("menu").unwrap().pad[0], Some(Bind::button(pad::LB)));
        // Clearing a secondary binding of a required action is fine.
        assert!(b.clear("jump", Device::Keyboard, 1).is_ok());
        assert_eq!(
            b.clear("jump", Device::Keyboard, 0),
            Err(BindError::WouldUnbind("jump"))
        );
    }

    #[test]
    fn device_and_slot_checks() {
        let mut b = Bindings::default();
        assert_eq!(
            b.assign("jump", 3, Bind::key(ch('P'))),
            Err(BindError::BadSlot)
        );
        assert_eq!(
            b.assign("jump", 2, Bind::button(pad::A)),
            Err(BindError::BadSlot)
        );
        assert_eq!(
            b.assign("nope", 0, Bind::key(ch('P'))),
            Err(BindError::UnknownAction)
        );
        // Same action, other slot: the slots swap.
        assert_eq!(
            b.assign("jump", 1, Bind::key(keys::SPACE)),
            Ok(Assigned::Moved)
        );
        assert_eq!(b.get("jump").unwrap().keys[0], Some(Bind::key(ch('Z'))));
    }

    #[test]
    fn reset_restores_defaults_and_takes_inputs_back() {
        let mut b = Bindings::default();
        b.assign("ping", 0, Bind::key(ch('Q'))).unwrap(); // tonic now has G
        b.reset_action("use_potion"); // takes Q back from ping
        assert_eq!(
            b.get("use_potion").unwrap().keys[0],
            Some(Bind::key(ch('Q')))
        );
        assert_eq!(b.get("ping").unwrap().first(Device::Keyboard), None);
        assert!(b.duplicates().is_empty());
        b.reset_all();
        assert_eq!(b, Bindings::default());
    }

    #[test]
    fn json_roundtrip_and_tolerance() {
        let mut b = Bindings::default();
        b.assign("attack", 0, Bind::key(ch('L'))).unwrap();
        b.assign("dash", 0, Bind::button(pad::LB)).unwrap();
        let v = b.to_json();
        assert_eq!(Bindings::from_json(&v), b);
        // Garbage, unknown actions, wrong devices, duplicates, unbound required actions.
        assert_eq!(
            Bindings::from_json(&serde_json::json!(3)),
            Bindings::default()
        );
        let v = serde_json::json!({
            "nonsense": { "keys": [] },
            "ping": { "keys": [{"t": "button", "index": 2}, null, null], "pad": [] },
            "dash": { "keys": [{"t": "key", "code": 81}, null, null], "pad": [] },
            "jump": { "keys": [null, null, null], "pad": [null, null] }
        });
        let r = Bindings::from_json(&v);
        assert_eq!(r.get("ping").unwrap().first(Device::Keyboard), None);
        // Q is both dash (earlier in the table) and the tonic: the tonic loses it.
        assert_eq!(r.get("dash").unwrap().keys[0], Some(Bind::key(ch('Q'))));
        assert_eq!(r.get("use_potion").unwrap().first(Device::Keyboard), None);
        assert_eq!(r.get("jump"), Bindings::default().get("jump"));
        assert!(r.duplicates().is_empty());
    }

    #[test]
    fn casts_are_written_when_they_differ_and_read_back() {
        let plain = Bindings::default();
        assert!(!plain.to_json().to_string().contains("layer"));
        let mut all = vec![plain.clone()];
        for l in Layout::ALL {
            let mut b = plain.clone();
            l.apply(&mut b);
            all.push(b);
        }
        // The modifier on a cast's button: in place of the usual one, and beside it.
        for slot in [0, 1] {
            let mut b = plain.clone();
            b.assign("ability_mod", slot, Bind::button(pad::B)).unwrap();
            all.push(b);
        }
        for b in all {
            assert_eq!(Bindings::from_json(&b.to_json()), b);
        }
    }

    #[test]
    fn a_new_action_leaves_the_players_keys_alone() {
        // Saved before `aim` (L, F) existed, by someone who pings with L.
        let mut b = Bindings::default();
        b.clear("aim", Device::Keyboard, 0).unwrap();
        b.assign("ping", 0, Bind::key(ch('L'))).unwrap();
        let mut v = b.to_json();
        v.as_object_mut().unwrap().remove("aim");
        let r = Bindings::from_json(&v);
        assert_eq!(r.get("ping").unwrap().keys[0], Some(Bind::key(ch('L'))));
        assert_eq!(
            r.get("aim").unwrap().first(Device::Keyboard),
            Some(Bind::key(ch('F')))
        );
    }

    #[test]
    fn casts_go_by_the_place_of_the_buttons_whatever_they_do_alone() {
        let mut b = Bindings::default();
        // Attack, jump, revive and the tonic all go somewhere else.
        b.assign("attack", 0, Bind::button(pad::RB)).unwrap();
        b.assign("jump", 0, Bind::button(pad::LB)).unwrap();
        b.assign("use_potion", 0, Bind::button(pad::DDOWN)).unwrap();
        b.assign("interact", 0, Bind::button(pad::RSTICK)).unwrap();
        for (a, face) in [
            ("ability_1", pad::X),
            ("ability_2", pad::Y),
            ("ability_3", pad::B),
            ("mend", pad::A),
        ] {
            assert_eq!(b.layer(a), Some(Bind::button(face)), "{a}");
            assert_eq!(
                b.how(a, Device::Gamepad),
                Prompt::Hold(Bind::axis(pad::LT, true), Bind::button(face)),
                "{a}"
            );
        }
        assert_eq!(Bindings::from_json(&b.to_json()), b);
        // A file from before the casts were part of the bindings.
        let mut old = b.to_json();
        for a in old.as_object_mut().unwrap().values_mut() {
            a.as_object_mut().unwrap().remove("layer");
        }
        assert_eq!(Bindings::from_json(&old), b);
    }

    #[test]
    fn a_modifier_on_a_face_button_trades_places_with_the_cast() {
        for from_attack in [false, true] {
            let mut b = Bindings::default();
            if from_attack {
                b.assign("attack", 0, Bind::axis(pad::LT, true)).unwrap();
            } else {
                b.assign("ability_mod", 0, Bind::button(pad::X)).unwrap();
            }
            let text = |b: &Bindings, a: &str| b.how(a, Device::Gamepad).text();
            assert_eq!(text(&b, "ability_mod"), "[X]");
            assert_eq!(text(&b, "attack"), "[LT]");
            assert_eq!(text(&b, "ability_1"), "[X+LT]");
            assert_eq!(text(&b, "ability_2"), "[X+Y]");
            b.reset_action("ability_mod");
            assert_eq!(text(&b, "ability_1"), "[LT+X]");
        }
    }

    fn assert_all_reachable(b: &Bindings, what: &str) {
        for d in ACTIONS.iter().filter(|d| d.required) {
            for dev in [Device::Keyboard, Device::Gamepad] {
                assert!(b.reachable(d.id, dev), "{what}: no {} on {dev:?}", d.id);
                assert_ne!(b.how(d.id, dev), Prompt::None, "{what}: {}", d.id);
            }
        }
        assert!(b.duplicates().is_empty(), "{what}: {:?}", b.duplicates());
    }

    #[test]
    fn no_single_change_of_the_standard_layout_loses_a_required_action() {
        changes_of(Layout::Standard);
    }

    #[test]
    fn no_single_change_of_the_left_hand_loses_a_required_action() {
        changes_of(Layout::LeftHand);
    }

    #[test]
    fn no_single_change_of_the_right_hand_loses_a_required_action() {
        changes_of(Layout::RightHand);
    }

    #[test]
    fn no_single_change_of_the_left_pad_loses_a_required_action() {
        changes_of(Layout::LeftPad);
    }

    #[test]
    fn no_single_change_of_the_right_pad_loses_a_required_action() {
        changes_of(Layout::RightPad);
    }

    /// Every action of layout `l` reset, cleared and given every input any layout uses, in every slot.
    /// (A test for each layout: they run side by side.)
    fn changes_of(l: Layout) {
        // (Fails to compile with another layout, which wants a test of its own.)
        match l {
            Layout::Standard
            | Layout::LeftHand
            | Layout::RightHand
            | Layout::LeftPad
            | Layout::RightPad => {}
        }
        let mut inputs: Vec<Bind> = Vec::new();
        for l in Layout::ALL {
            let mut b = Bindings::default();
            l.apply(&mut b);
            for a in b.map.values() {
                inputs.extend(a.all().chain(a.layer));
            }
        }
        inputs.sort();
        inputs.dedup();
        let mut start = Bindings::default();
        l.apply(&mut start);
        assert_all_reachable(&start, l.label());
        for d in ACTIONS {
            let what = |did: &str| format!("{l:?}: {did} {}", d.id);
            let mut reset = start.clone();
            reset.reset_action(d.id);
            assert_all_reachable(&reset, &what("reset"));
            assert_eq!(
                Bindings::from_json(&reset.to_json()),
                reset,
                "{}",
                what("reset")
            );
            for dev in [Device::Keyboard, Device::Gamepad] {
                for slot in 0..dev.slots() {
                    let mut b = start.clone();
                    if b.clear(d.id, dev, slot).is_err() {
                        assert_eq!(b, start);
                    }
                    assert_all_reachable(&b, &what("clear"));
                    for i in inputs.iter().filter(|i| i.device() == dev) {
                        let mut b = start.clone();
                        if b.assign(d.id, slot, *i).is_err() {
                            // (As it was: looked at above.)
                            assert_eq!(b, start);
                        } else {
                            let what = what(&format!("{} for", i.label()));
                            assert_all_reachable(&b, &what);
                            if slot == 0 {
                                assert_eq!(Bindings::from_json(&b.to_json()), b, "{what}");
                            }
                        }
                        // And back.
                        b.reset_action(d.id);
                        if b != reset {
                            let what = what(&format!("{} for, reset", i.label()));
                            assert_all_reachable(&b, &what);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn a_reset_gives_a_required_action_something_in_return() {
        let mut b = Bindings::default();
        Layout::LeftHand.apply(&mut b);
        b.reset_action("aim");
        assert_eq!(b.how("aim", Device::Keyboard).text(), "[L]");
        assert_eq!(b.how("attack", Device::Keyboard).text(), "[C]");
        // Nothing to give: the row stays.
        Layout::LeftPad.apply(&mut b);
        let was = b.clone();
        b.reset_action("ping");
        assert_eq!(b.how("ping", Device::Gamepad).text(), "[L3+LB]");
        b.reset_action("inventory");
        assert_eq!(b.how("inventory", Device::Gamepad).text(), "[L3+Back]");
        assert_eq!(b.map["jump"].pad, was.map["jump"].pad);
        b.reset_action("ability_mod");
        assert_eq!(b.how("attack", Device::Gamepad).text(), "[L3]");
        assert_eq!(b.how("world_map", Device::Gamepad).text(), "[LT+L3]");
    }

    #[test]
    fn the_modifier_stays_while_a_required_action_needs_it() {
        for (l, stick) in [
            (Layout::LeftPad, pad::LSTICK),
            (Layout::RightPad, pad::RSTICK),
        ] {
            let mut b = Bindings::default();
            l.apply(&mut b);
            let needs = Err(BindError::WouldUnbind("inventory"));
            assert_eq!(b.clear("ability_mod", Device::Gamepad, 0), needs);
            assert_eq!(
                b.assign("emote", 0, Bind::button(stick)).map(|_| ()),
                needs,
                "{l:?}"
            );
            // A file without it gets it back, and keeps the rest.
            let mut bad = b.clone();
            bad.slots_mut("ability_mod", Device::Gamepad).fill(None);
            let r = Bindings::from_json(&bad.to_json());
            assert_all_reachable(&r, l.label());
            assert_eq!(r.pad_half(), Some(l));
            assert_eq!(r.map["jump"], b.map["jump"]);
            // Once the inventory has a button of its own, the modifier can go.
            let free = Bind::button(pad::GUIDE);
            b.assign("inventory", 0, free).unwrap();
            b.clear("ability_mod", Device::Gamepad, 0).unwrap();
        }
    }

    #[test]
    fn a_second_modifier_only_hides_the_cast_under_it() {
        let mut b = Bindings::default();
        let text = |b: &Bindings, a: &str| b.how(a, Device::Gamepad).text();
        b.assign("ability_mod", 1, Bind::button(pad::Y)).unwrap();
        assert_eq!(b.layer("ability_2"), None);
        // On to another face button: that one is hidden now, the first is back.
        b.assign("ability_mod", 1, Bind::button(pad::B)).unwrap();
        assert_eq!(text(&b, "ability_2"), "[LT+Y]");
        assert_eq!(b.layer("ability_3"), None);
        let mut b = Bindings::from_json(&b.to_json());
        let mut reset = b.clone();
        reset.reset_action("ability_mod");
        b.clear("ability_mod", Device::Gamepad, 1).unwrap();
        for b in [b, reset] {
            assert_eq!(text(&b, "ability_2"), "[LT+Y]");
            assert_eq!(text(&b, "ability_3"), "[LT+B]");
        }
    }

    #[test]
    fn an_old_file_with_the_modifier_on_a_face_button_still_casts() {
        for (face, cast, owner) in [
            (pad::X, "ability_1", "attack"),
            (pad::Y, "ability_2", "use_potion"),
            (pad::B, "ability_3", "interact"),
            (pad::A, "mend", "jump"),
        ] {
            let mut b = Bindings::default();
            b.assign("ability_mod", 0, Bind::button(face)).unwrap();
            assert_eq!(b.how(owner, Device::Gamepad).text(), "[LT]");
            let mut old = b.to_json();
            for a in old.as_object_mut().unwrap().values_mut() {
                a.as_object_mut().unwrap().remove("layer");
            }
            assert_eq!(Bindings::from_json(&old), b, "{cast}");
            assert_eq!(b.layer(cast), Some(Bind::axis(pad::LT, true)));
        }
    }

    /// Everything one has to be able to do.
    const ESSENTIAL: [&str; 18] = [
        "move_left",
        "move_right",
        "move_up",
        "move_down",
        "jump",
        "attack",
        "charge",
        "dash",
        "use_potion",
        "interact",
        "ability_1",
        "ability_2",
        "ability_3",
        "mend",
        "menu",
        "inventory",
        "world_map",
        "ping",
    ];

    fn in_reach(l: Layout, b: Bind) -> bool {
        use keys::*;
        let any = |s: &str, more: &[u32]| match b {
            Bind::Key { code } => {
                more.contains(&code) || char::from_u32(code).is_some_and(|c| s.contains(c))
            }
            _ => false,
        };
        match l {
            Layout::Standard => true,
            Layout::LeftHand => any(
                "QWERTASDFGZXCVB12345",
                &[TAB, SHIFT, CAPS, SPACE, ESCAPE, F1, QUOTE_LEFT],
            ),
            Layout::RightHand => {
                let mut more = vec![
                    LEFT, RIGHT, UP, DOWN, ENTER, BACKSPACE, INSERT, DELETE, HOME, END, F12,
                    KP_PERIOD, ESCAPE,
                ];
                more.extend(KP_0..KP_0 + 10);
                any("YUIOPHJKLNM,./;'[]\\-=", &more)
            }
            Layout::LeftPad | Layout::RightPad => l.on_half(b),
        }
    }

    #[test]
    fn one_hand_reaches_everything_that_matters() {
        for l in Layout::ALL {
            let Some(dev) = l.device() else { continue };
            for (id, binds, _) in l.rows() {
                assert!(action_def(id).is_some(), "{id}");
                assert!(binds.len() <= dev.slots(), "{id}");
            }
            let mut b = Bindings::default();
            l.apply(&mut b);
            assert!(b.duplicates().is_empty(), "{l:?}: {:?}", b.duplicates());
            for a in ESSENTIAL {
                assert_ne!(b.how(a, dev), Prompt::None, "{l:?}: {a}");
            }
            let half = (dev == Device::Gamepad).then_some(l);
            assert_eq!(b.pad_half(), half);
            assert_eq!(b.right_stick_moves(), l == Layout::RightPad);
            assert_eq!(b.moves_without_arrows(), l == Layout::LeftHand);
            let mut layers = Vec::new();
            for d in ACTIONS {
                let a = b.get(d.id).unwrap();
                for i in a.slots(dev).iter().flatten() {
                    assert!(in_reach(l, *i), "{l:?}: {} on {}", d.id, i.label());
                }
                if dev == Device::Gamepad
                    && let Some(i) = a.layer
                {
                    assert!(in_reach(l, i), "{l:?}: {}", d.id);
                    assert_eq!(b.layer(d.id), Some(i), "{l:?}: {}", d.id);
                    assert!(!layers.contains(&i), "{l:?}: {} twice", i.label());
                    layers.push(i);
                }
            }
            assert_eq!(Bindings::from_json(&b.to_json()), b, "{l:?}");
        }
    }

    /// The five notes of the easy scale (in every octave), the beat, the book and the way back,
    /// with the inputs of one hand.
    #[test]
    fn one_hand_plays_an_instrument() {
        use crate::logic::music::scale::{Button, KEYS, PADS, Shift, note};
        use crate::logic::music::{Instrument, Mode};
        for l in Layout::ALL {
            let Some(dev) = l.device() else { continue };
            let mut b = Bindings::default();
            l.apply(&mut b);
            let has = |a: &str| b.prompt(a, dev).is_some();
            assert_ne!(b.how("instrument", dev), Prompt::None, "{l:?}");
            for a in ["music_beat", "music_book", "music_scale"] {
                assert!(has(a), "{l:?}: {a}");
            }
            let away = b.music_away(dev);
            assert!(in_reach(l, away), "{l:?}: {}", away.label());
            assert_eq!(b.owner(away, Set::Music), None, "{l:?}");
            let pad = dev == Device::Gamepad;
            let octaves: &[i8] = if pad && has("music_up") && has("music_down") {
                &[-1, 0, 1]
            } else {
                &[0]
            };
            let mut notes = Vec::new();
            for i in 0..if pad { PADS } else { KEYS } {
                let (id, button) = if pad {
                    (format!("note_pad_{}", i + 1), Button::Pad(i))
                } else {
                    (format!("note_{}", i + 1), Button::Key(i))
                };
                if has(&id) {
                    notes.extend(octaves.iter().map(|o| {
                        let shift = Shift {
                            sharp: false,
                            octave: *o,
                        };
                        note(Instrument::Lute, Mode::Easy, button, shift)
                    }));
                }
            }
            for want in (0..3).flat_map(|o| [0, 2, 4, 7, 9].map(|n| o * 12 + n)) {
                assert!(notes.contains(&want), "{l:?}: note {want}");
            }
        }
        let away = |b: &Bindings| b.music_away(Device::Keyboard).label();
        let mut b = Bindings::default();
        assert_eq!(away(&b), "Esc");
        // A pause key that is a note does not end the music.
        b.assign("menu", 0, Bind::key(ch('Z'))).unwrap();
        assert_eq!(away(&b), "Esc");
    }

    #[test]
    fn a_layout_leaves_the_other_device_alone_and_is_recognised() {
        let mut mine = Bindings::default();
        mine.assign("ping", 0, Bind::key(ch('B'))).unwrap();
        mine.assign("ping", 0, Bind::button(pad::RB)).unwrap();
        assert_eq!(Layout::current(&mine), None);
        assert_eq!(
            Layout::current(&Bindings::default()),
            Some(Layout::Standard)
        );
        for l in Layout::ALL {
            let mut b = mine.clone();
            l.apply(&mut b);
            if let Some(dev) = l.device() {
                assert_eq!(Layout::current_on(&b, dev), Some(l));
                let other = match dev {
                    Device::Keyboard => Device::Gamepad,
                    Device::Gamepad => Device::Keyboard,
                };
                for d in ACTIONS {
                    let (now, was) = (b.get(d.id).unwrap(), mine.get(d.id).unwrap());
                    assert_eq!(now.slots(other), was.slots(other), "{l:?} {}", d.id);
                }
            }
            let mut b = Bindings::default();
            l.apply(&mut b);
            assert_eq!(Layout::current(&b), Some(l));
            assert!(!l.label().is_empty() && l.help().ends_with('.') && l.help().len() <= 150);
            Layout::Standard.apply(&mut b);
            assert_eq!(b, Bindings::default());
        }
        // One hand needs taps for holds; going back leaves them.
        let mut s = crate::logic::prefs::Settings::default();
        Layout::Standard.settings(&mut s);
        assert_eq!(s, crate::logic::prefs::Settings::default());
        Layout::LeftPad.settings(&mut s);
        assert!(s.access.auto_run && s.gameplay.revive_toggle);
        let with = s.clone();
        Layout::Standard.settings(&mut s);
        assert_eq!(s, with);
    }

    #[test]
    fn names() {
        assert_eq!(key_name(keys::ESCAPE), "Esc");
        assert_eq!(key_name(ch('j')), "J");
        assert_eq!(key_name(keys::F1 + 4), "F5");
        assert_eq!(key_name(keys::QUOTE_LEFT), "~");
        assert_eq!(key_name(keys::KP_0 + 7), "Num7");
        assert_eq!(key_name(keys::KP_ADD), "Num+");
        assert_eq!(Bind::Mouse { button: 8 }.label(), "M4");
        let mut b = Bindings::default();
        b.assign("attack", 1, Bind::Mouse { button: 2 }).unwrap();
        assert_eq!(Bindings::from_json(&b.to_json()), b);
        let c = Bindings::default();
        assert_eq!(
            c.prompt("dev_console", Device::Keyboard).unwrap().label(),
            "~"
        );
        assert_eq!(Bind::axis(pad::LT, true).label(), "LT");
        assert_eq!(Bind::button(pad::START).label(), "Start");
    }
}
