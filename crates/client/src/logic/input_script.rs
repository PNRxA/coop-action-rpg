//! Input scripts for play-testing the real game: a tiny line-based language whose steps the
//! `InputScript` node (`nodes/input_script.rs`) turns into genuine Godot input events
//! (`Input.parse_input_event`), so menus, focus, the input map and rebinding are exercised
//! exactly as a player's keyboard / gamepad would.
//!
//! ```text
//! # comment
//! wait 1.5              # seconds
//! key Enter             # tap a key (held ~3 frames)
//! key D 1.2             # hold a key for 1.2 s (blocks the script while held)
//! down D / up D         # press / release without blocking (combine keys)
//! pad 0                 # tap a gamepad button (Godot JoyButton index; A=0 B=1 X=2 Y=3 ...)
//! pad 0 0.5             # hold it
//! paddown 9 / padup 9
//! axis 0 -1.0 0.8       # gamepad axis 0 at -1.0 for 0.8 s, then back to 0
//! axisto 4 1.0          # push an axis and leave it there (a trigger held; 0 lets go)
//! type Hello there      # text: one key event per character (for LineEdits)
//! shot title            # save <shots dir>/<nn>_title.png
//! state before          # log (as "before") where the player is, their swings so far,
//!                         # which screen and developer tool are open, HP and the foes in view
//! words                 # log every text on screen (labels, buttons), top to bottom
//! focus                 # log the control that has keyboard focus
//! log any text          # print "[input] any text"
//! video windowed 2        # settings: window mode (windowed|fullscreen|exclusive|maximized)
//!                         # and windowed scale, then log the window / viewport sizes
//! layout Left hand (keys)  # settings: bindings and hold options of that layout
//! option wheel            # settings: the next value of an option of the Access page
//! window                  # log the window / viewport sizes
//! mouse 320 180           # move the mouse to a point of the 640x360 view
//! click 320 180           # left click there (`click 320 180 2`: right button)
//! mousedown / mouseup     # press / release the left button at the cursor (then `mouse` drags)
//! mouseon Resume          # move the mouse there (for `mousedown`, `mouseup`)
//! clickon Resume          # left click the middle of the visible button / control with
//!                         # that text (logs what it hit, or that nothing matched)
//! waitfor Bryn joined     # wait until something visible has that in its text (60 s at most,
//!                         # then an error in the log, and on)
//! waitfile /tmp/go        # wait until this file is there (four minutes at most, then the same): the
//!                         # test outside says when to go on
//! typefile /tmp/code      # type what is in a file (a join code; it is not logged)
//! wheel -1                # mouse wheel at the cursor (negative = up)
//! check menu              # run the layout check (`nodes/ui_check.rs`) on what is on screen
//! quit                  # end the game
//! ```

#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    Wait(f32),
    /// Key name as Godot's `OS.find_keycode_from_string` reads it; hold seconds (0 = tap).
    Key(String, f32),
    KeyDown(String),
    KeyUp(String),
    Pad(i32, f32),
    PadDown(i32),
    PadUp(i32),
    Axis(i32, f32, f32),
    AxisTo(i32, f32),
    Type(String),
    Shot(String),
    Focus,
    /// Log every text on screen.
    Words,
    /// Log the player's place and swings, and what is open.
    State(String),
    Log(String),
    /// Window mode and windowed scale (through the saved settings, like the Video screen).
    Video(String, u8),
    /// A one-handed layout by its label, with the options it needs.
    Layout(String),
    /// Steps an accessibility option (`logic::access::OPTIONS`) by its id.
    Option(String),
    /// Log the window state.
    Window,
    /// Mouse motion to a point of the 640x360 view.
    Mouse(f32, f32),
    /// Click at a point (button 1 = left, 2 = right).
    Click(f32, f32, i32),
    /// Press (true) or release the left button at the cursor.
    MouseHold(bool),
    /// Click the visible control showing this text.
    ClickOn(String),
    MouseOn(String),
    /// Mouse wheel steps at the cursor (negative = up).
    Wheel(i32),
    /// Wait until a visible control has this in its text, at most so many seconds.
    WaitFor(String, f32),
    /// Wait until this file is there, at most so many seconds.
    WaitFile(String, f32),
    /// Type what is in a file.
    TypeFile(String),
    /// Run the layout check on the current screen (logs `[ui-check] <name>: ...`).
    Check(String),
    Quit,
}

/// How long `waitfor` waits before it says that it was in vain and the script goes on.
const WAIT_FOR_SECS: f32 = 60.0;
/// The same for `waitfile`.
const WAIT_FILE_SECS: f32 = 240.0;

/// How long a "tap" keeps a key down: long enough for every physics tick and `_process`
/// reader to see `is_action_just_pressed`.
pub const TAP_SECS: f32 = 0.06;

/// Parses a script; errors name the line.
pub fn parse(text: &str) -> Result<Vec<Step>, String> {
    let mut out = Vec::new();
    for (n, raw) in text.lines().enumerate() {
        let line = raw.split(" #").next().unwrap_or("").trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (cmd, rest) = line.split_once(' ').unwrap_or((line, ""));
        let rest = rest.trim();
        let args: Vec<&str> = rest.split_whitespace().collect();
        let num = |i: usize, default: Option<f32>| -> Result<f32, String> {
            match args.get(i) {
                Some(a) => a
                    .parse::<f32>()
                    .map_err(|_| format!("line {}: '{a}' is not a number", n + 1)),
                None => default.ok_or_else(|| format!("line {}: '{cmd}' needs a number", n + 1)),
            }
        };
        let first = || -> Result<String, String> {
            args.first()
                .map(|s| s.to_string())
                .ok_or_else(|| format!("line {}: '{cmd}' needs an argument", n + 1))
        };
        let step = match cmd {
            "wait" => Step::Wait(num(0, None)?),
            "key" => Step::Key(first()?, num(1, Some(0.0))?),
            "down" => Step::KeyDown(first()?),
            "up" => Step::KeyUp(first()?),
            "pad" => Step::Pad(num(0, None)? as i32, num(1, Some(0.0))?),
            "paddown" => Step::PadDown(num(0, None)? as i32),
            "padup" => Step::PadUp(num(0, None)? as i32),
            "axis" => Step::Axis(num(0, None)? as i32, num(1, None)?, num(2, Some(0.3))?),
            "axisto" => Step::AxisTo(num(0, None)? as i32, num(1, None)?),
            "type" => Step::Type(rest.to_owned()),
            "typefile" => Step::TypeFile(rest.to_owned()),
            "waitfor" => Step::WaitFor(rest.to_owned(), WAIT_FOR_SECS),
            "waitfile" => Step::WaitFile(rest.to_owned(), WAIT_FILE_SECS),
            "layout" => Step::Layout(rest.to_owned()),
            "option" => Step::Option(first()?),
            "shot" => Step::Shot(first()?),
            "focus" => Step::Focus,
            "words" => Step::Words,
            "state" => Step::State(rest.to_owned()),
            "log" => Step::Log(rest.to_owned()),
            "video" => Step::Video(first()?, num(1, Some(0.0))? as u8),
            "window" => Step::Window,
            "mouse" => Step::Mouse(num(0, None)?, num(1, None)?),
            "click" => Step::Click(num(0, None)?, num(1, None)?, num(2, Some(1.0))? as i32),
            "mousedown" => Step::MouseHold(true),
            "mouseup" => Step::MouseHold(false),
            "clickon" => Step::ClickOn(rest.to_owned()),
            "mouseon" => Step::MouseOn(rest.to_owned()),
            "wheel" => Step::Wheel(num(0, None)? as i32),
            "check" => Step::Check(if rest.is_empty() {
                "screen".into()
            } else {
                rest.to_owned()
            }),
            "quit" => Step::Quit,
            other => return Err(format!("line {}: unknown command '{other}'", n + 1)),
        };
        out.push(step);
    }
    Ok(out)
}

/// A shot file name: `<nn>_<name>.png` with anything but `[A-Za-z0-9_-]` replaced.
pub fn shot_file(index: usize, name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{index:03}_{clean}.png")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_command() {
        let s = parse(
            "# hi\nwait 1.5\nkey Enter\nkey D 1.2 # hold\ndown Space\nup Space\npad 0\npad 1 0.5\n\
             paddown 9\npadup 9\naxis 0 -1 0.8\naxis 1 1\naxisto 4 1.0\nlayout Left hand (keys)\noption wheel\ntype Hello there\nshot title screen\n\
             focus\nwords\nstate a b\nlog hi there\nmouse 10 20\nclick 1 2\nclick 3 4 2\nmousedown\nmouseup\nclickon Play now\nmouseon Play now\n\
             waitfor Bryn is in\nwaitfile /tmp/go\ntypefile /tmp/code\n\
             wheel -2\ncheck pause\nquit\n",
        )
        .unwrap();
        assert_eq!(
            s,
            vec![
                Step::Wait(1.5),
                Step::Key("Enter".into(), 0.0),
                Step::Key("D".into(), 1.2),
                Step::KeyDown("Space".into()),
                Step::KeyUp("Space".into()),
                Step::Pad(0, 0.0),
                Step::Pad(1, 0.5),
                Step::PadDown(9),
                Step::PadUp(9),
                Step::Axis(0, -1.0, 0.8),
                Step::Axis(1, 1.0, 0.3),
                Step::AxisTo(4, 1.0),
                Step::Layout("Left hand (keys)".into()),
                Step::Option("wheel".into()),
                Step::Type("Hello there".into()),
                Step::Shot("title".into()),
                Step::Focus,
                Step::Words,
                Step::State("a b".into()),
                Step::Log("hi there".into()),
                Step::Mouse(10.0, 20.0),
                Step::Click(1.0, 2.0, 1),
                Step::Click(3.0, 4.0, 2),
                Step::MouseHold(true),
                Step::MouseHold(false),
                Step::ClickOn("Play now".into()),
                Step::MouseOn("Play now".into()),
                Step::WaitFor("Bryn is in".into(), WAIT_FOR_SECS),
                Step::WaitFile("/tmp/go".into(), WAIT_FILE_SECS),
                Step::TypeFile("/tmp/code".into()),
                Step::Wheel(-2),
                Step::Check("pause".into()),
                Step::Quit,
            ]
        );
    }

    #[test]
    fn errors_name_the_line() {
        assert!(parse("wait\n").unwrap_err().contains("line 1"));
        assert!(parse("wait 1\nfly 2\n").unwrap_err().contains("line 2"));
        assert!(parse("key\n").is_err());
        assert!(parse("wait x\n").is_err());
    }

    #[test]
    fn shot_names_are_safe() {
        assert_eq!(shot_file(3, "a b/c"), "003_a_b_c.png");
    }

    /// Photo mode's stage presses every key that is bound to anything (but for those that leave it, and
    /// the developer tools').
    #[test]
    fn photo_modes_stage_leaves_no_key_out() {
        use crate::logic::bindings::{ACTIONS, Bindings, Device};
        let steps = parse(include_str!("../../../../scripts/input/photo_coop.txt")).unwrap();
        let from = Step::Log("every key".into());
        let to = Step::Log("every key was pressed".into());
        let part = steps.split(|s| *s == from || *s == to).nth(1).unwrap();
        let pressed = |label: &str| {
            part.iter()
                .any(|s| matches!(s, Step::Key(k, _) if k.eq_ignore_ascii_case(label)))
        };
        let b = Bindings::default();
        let missing: Vec<_> = (ACTIONS.iter())
            .filter(|d| !matches!(d.id, "menu" | "photo" | "dev_menu" | "dev_console"))
            .flat_map(|d| {
                b.get(d.id)
                    .unwrap()
                    .slots(Device::Keyboard)
                    .iter()
                    .flatten()
            })
            .map(|b| b.label())
            .filter(|l| l != "H" && !pressed(l))
            .collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
}
