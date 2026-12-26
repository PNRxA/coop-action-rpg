//! The words of the screens for hosting online and joining with a code (`nodes/game/play_menu.rs`,
//! `nodes/game/host_window.rs`). What states and failures read like is in `logic/online.rs`.

use coop_protocol::StoreState;

use super::online::{self, DevTools, LIKE_THIS, Line, Target, Typed, read_code};

/// What the page to join with a code says under its field while one types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Note {
    pub text: String,
    /// What was typed can't be right, however it goes on.
    pub wrong: bool,
    /// It belongs on the other page.
    pub address: Option<String>,
}

/// `done`: the player says that this is all of it.
pub fn code_note(typed: &str, done: bool) -> Note {
    let plain = |text: &str, wrong: bool| Note {
        text: text.to_owned(),
        wrong,
        address: None,
    };
    match read_code(typed) {
        Typed::Code(_) => plain(LIKE_THIS, false),
        Typed::Address(a) => Note {
            address: Some(a),
            ..plain("That is a server address, not a code.", true)
        },
        Typed::Nothing(why) => {
            // (Everybody's code is too short at first.)
            let growing = why.contains("too short") && !done;
            if growing || why == LIKE_THIS {
                plain(LIKE_THIS, done && !typed.trim().is_empty())
            } else {
                plain(why, true)
            }
        }
    }
}

/// The box on the page where one starts hosting, and on the one where one types a code. Each is a
/// choice of its own.
pub const HIDE_ADDRESS: &str = "Hide my IP address (slower)";

/// The button that says who may use the developer tools in our world.
pub fn dev_button(who: DevTools) -> String {
    format!("Developer tools: {}", who.label())
}

/// Under it, before hosting.
pub fn dev_note(who: DevTools) -> &'static str {
    match who {
        DevTools::Off => "Nobody can use them in your world, you neither.",
        DevTools::Host => "You can use them in your world (F1). The others are told when you do.",
        DevTools::Everyone => {
            "Everybody in your world can use them (F1): foes, items, levels, all of it."
        }
    }
}

/// Under the box when hosting: who can see whose address. A host who hides covers the guests too.
pub fn host_address_note(hide: bool) -> &'static str {
    if hide {
        "Only the online server can see your IP address. Your friends' addresses are hidden too."
    } else {
        "Whoever has the code can see your IP address and the addresses in your home network."
    }
}

/// The host has decided it for everybody: in place of the note, and in the feed on coming in.
pub const HOST_HIDES: &str = "This host hides everyone's IP address.";

/// Under the box when joining with a code. `host_hides`: see [`HOST_HIDES`].
pub fn guest_address_note(hide: bool, host_hides: bool) -> &'static str {
    match (hide, host_hides) {
        (_, true) => HOST_HIDES,
        (false, _) => "The host can see your IP address and the addresses in your home network.",
        (true, _) => {
            "Only the online server can see your IP address. This does not hide the host's address \
             from you."
        }
    }
}

/// A host whose folder takes no files.
pub const NOT_KEPT: &str = "You can host without keeping your world. Its chest and market don't \
     work then, and what is done there is gone when you stop.";

/// The code in the window, a row of the Party window and the feed.
pub fn code_shown(code: &str, hide: bool) -> &str {
    if hide { online::HIDDEN_CODE } else { code }
}

/// The row of the Party window that leads to the hosting window.
pub fn party_row(line: &Line, open: bool, code: Option<&str>, hide: bool) -> String {
    match (line, code) {
        (Line::Online, _) if !open => "Hosting: closed to new guests".into(),
        (Line::Online, Some(c)) => format!("Friends join with {}", code_shown(c, hide)),
        (Line::Starting | Line::Online, _) => "Hosting: going online...".into(),
        (Line::Retrying(_), _) => "Hosting: friends can't join now".into(),
        (Line::Failed(_), _) => "Hosting: not online. See why".into(),
    }
}

/// `Bryn`, `Bryn and Cass`, `Bryn, Cass and 3 more`.
pub fn names(all: &[String]) -> String {
    match all {
        [] => "Nobody".into(),
        [a] => a.clone(),
        [a, b] => format!("{a} and {b}"),
        [a, b, c] => format!("{a}, {b} and {c}"),
        [a, b, rest @ ..] => format!("{a}, {b} and {} more", rest.len()),
    }
}

/// Under *Stop hosting?*.
pub fn stop_question(guests: &[String], kept: bool) -> String {
    let who = match guests {
        [] => "Nobody else is in.".to_owned(),
        [a] => format!("{a} is still in and will play on alone."),
        more => format!("{} are still in and will play on alone.", names(more)),
    };
    let world = if kept {
        "You play on alone where you are. Your world is kept: host it again whenever you like. The \
         code will be a new one."
    } else {
        "You play on alone where you are. This world is not kept: it is gone then."
    };
    format!("{who}\n\n{world}")
}

/// Under *Remove NAME?*.
pub fn remove_question(name: &str) -> String {
    format!(
        "{name} plays on alone and can't come back as this player while you host. Someone who knows \
         the code could still return as a new player, so change the code to keep them out. Your \
         other friends stay in."
    )
}

/// Under *New code?*.
pub const NEW_CODE_QUESTION: &str = "Those who are in stay. The old code lets nobody in any more.";

/// What became of it. `there`: the new one stands in the window.
pub fn new_code_note(done: bool, there: bool) -> &'static str {
    match (done, there) {
        (true, true) => "The code is new: tell those who are still to come.",
        (true, false) => "The old code lets nobody in any more; waiting for a new one.",
        (false, _) => {
            "The online server can't give out a new code yet. The old one still lets friends in, \
             unless you close your world to new guests."
        }
    }
}

/// Somebody has come into the world we are in. Only for worlds of friends: on a server for many it
/// would be said all the time.
pub fn joined(name: &str, target: &Target, host: &str) -> Option<String> {
    match target {
        Target::Own => Some(format!("{name} joined your world")),
        Target::Code(_) => Some(format!("{name} joined {} world", online::whose(host))),
        Target::Address(_) => None,
    }
}

/// In a hosted world, the first time its chest or market is opened: with whom the things are.
/// (Nothing can be put into those of a world that is not kept, and the screen says so.)
pub fn goods_rest_with(target: &Target, host: &str, state: StoreState) -> Option<String> {
    if !matches!(state, StoreState::Kept | StoreState::Trouble) {
        return None;
    }
    match target {
        Target::Own => Some(
            "This is on your computer: friends reach it only while you host this world.".into(),
        ),
        Target::Code(_) => Some(format!(
            "This is on {} computer: you reach it only while that world is open.",
            online::whose(host)
        )),
        Target::Address(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::online::Trouble;

    #[test]
    fn a_code_is_judged_while_it_is_typed() {
        for t in ["", "7", "7K3M-", "7k3m qx9d"] {
            let n = code_note(t, false);
            assert_eq!((n.text.as_str(), n.wrong), (LIKE_THIS, false), "{t}");
        }
        assert!(code_note("7K3M", true).text.contains("too short"));
        assert!(code_note("7K3M", true).wrong);
        assert!(!code_note("", true).wrong);
        assert!(code_note("7K3M-QX9D-7K3M", false).text.contains("too long"));
        assert!(code_note("7K3M-QX9D-7K3M", false).wrong);
        let n = code_note(" play.example:7777 ", false);
        assert_eq!(n.address.as_deref(), Some("play.example:7777"));
    }

    #[test]
    fn the_box_says_who_sees_whose_address() {
        assert_eq!(HIDE_ADDRESS, "Hide my IP address (slower)");
        let both = "Your friends' addresses are hidden too.";
        assert!(host_address_note(true).ends_with(both));
        assert!(host_address_note(false).starts_with("Whoever has the code can see your"));
        assert!(!host_address_note(false).contains(both));
        // A guest hides their own and nobody else's; a host may hide everybody's.
        assert!(guest_address_note(true, false).contains("does not hide the host's"));
        assert!(guest_address_note(false, false).starts_with("The host can see your"));
        for hide in [false, true] {
            let note = guest_address_note(hide, true);
            assert_eq!(note, "This host hides everyone's IP address.");
        }
    }

    #[test]
    fn a_hidden_code_is_in_no_row() {
        let row = |l: &Line, open, hide| party_row(l, open, Some("7K3M-QX9D"), hide);
        assert_eq!(
            row(&Line::Online, true, false),
            "Friends join with 7K3M-QX9D"
        );
        for l in [
            Line::Starting,
            Line::Online,
            Line::Retrying(Trouble::Unreachable),
            Line::Failed(Trouble::NotTrusted),
        ] {
            assert!(!row(&l, true, true).contains("7K3M"));
            assert!(!row(&l, false, false).contains("7K3M"));
        }
    }

    #[test]
    fn who_is_still_in() {
        let of = |n: usize| -> Vec<String> {
            ["Bryn", "Cass", "Dee", "Eli"][..n]
                .iter()
                .map(|s| (*s).to_owned())
                .collect()
        };
        assert!(stop_question(&of(0), true).starts_with("Nobody else is in."));
        assert!(stop_question(&of(1), true).starts_with("Bryn is still in"));
        assert!(stop_question(&of(2), true).starts_with("Bryn and Cass are"));
        assert_eq!(names(&of(4)), "Bryn, Cass and 2 more");
        assert!(stop_question(&of(1), false).contains("not kept"));
    }

    #[test]
    fn only_friends_are_announced() {
        let by = |t: &Target| joined("Bryn", t, "Ada");
        assert_eq!(by(&Target::Own).unwrap(), "Bryn joined your world");
        let code = Target::Code("7K3M-QX9D".into());
        assert_eq!(by(&code).unwrap(), "Bryn joined Ada's world");
        assert_eq!(by(&Target::Address("ws://x".into())), None);
        let rest = |state| goods_rest_with(&code, "", state);
        assert!(!rest(StoreState::Kept).unwrap().contains("7K3M"));
        // (Its chest and market say themselves that they don't work there.)
        assert_eq!(rest(StoreState::Off), None);
        assert!(NOT_KEPT.contains("chest and market don't work"));
    }

    #[test]
    fn a_plain_remove_does_not_promise_a_way_back() {
        let q = remove_question("Bryn");
        assert!(q.contains("can't come back as this player"), "{q}");
        assert!(q.contains("change the code to keep them out"), "{q}");
    }

    #[test]
    fn a_new_code_says_what_it_does() {
        assert!(NEW_CODE_QUESTION.contains("Those who are in stay."));
        assert!(new_code_note(true, false).contains("waiting"));
        assert!(new_code_note(true, true).contains("The code is new"));
        assert!(new_code_note(false, true).contains("The old one still lets friends in"));
    }
}
