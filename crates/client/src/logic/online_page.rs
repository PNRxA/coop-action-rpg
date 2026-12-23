//! The words of the screens for hosting online and joining with a code (`nodes/game/play_menu.rs`,
//! `nodes/game/host_window.rs`). What states and failures read like is in `logic/online.rs`.

use super::online::{self, LIKE_THIS, Line, Target, Typed, read_code};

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

/// Before somebody hosts, or joins with a code, for the first time.
pub const ADDRESSES: &str = "Friends' computers talk to each other directly where they can. That is \
     the fastest way, but the host and each guest can then see each other's internet address, and \
     the addresses in their home networks.\n\nYou can hide yours. Then everything you send goes \
     through the online server, which is slower.\n\nSettings, Gameplay: Hide my IP address \
     changes it later.";
pub const SHOW_ADDRESS: &str = "Play directly (faster)";
pub const HIDE_ADDRESS: &str = "Hide my IP address (slower)";

/// A host whose folder takes no files.
pub const NOT_KEPT: &str = "You can host without keeping your world. What is done there, and what \
     lies in its chest and market, is then gone when you stop.";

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
        "{name} plays on alone. With the code they could come back: change it, and they can't. The \
         friends who are in stay in either way; whoever is just coming in may need the new code."
    )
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
pub fn goods_rest_with(target: &Target, host: &str) -> Option<String> {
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
        assert!(!goods_rest_with(&code, "").unwrap().contains("7K3M"));
    }
}
