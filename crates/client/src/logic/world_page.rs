//! What the World page says (`nodes/game/world_page.rs`): whether the server keeps this world,
//! who belongs to it and when they were last here, in plain words. Also the world field of the
//! connect screen (`code#password`).

use std::collections::{BTreeMap, BTreeSet};

use coop_protocol::{
    Appearance, KnownPlayer, MAX_NAME_LEN, PartyMember, PlayerId, PublicId, StoreInfo, StoreState,
    WorldPage, normalize_world_code,
};

use super::dev::snapshot::civil;

/// Longest password a server takes, in bytes (`store::password::MAX_LEN` there); a longer one
/// would be ignored and leave the world open.
pub const MAX_PASSWORD: usize = 64;
/// Most characters of the world field: a code, `#` and a password.
pub const MAX_WORLD_FIELD: usize = 128;

const DAY: i64 = 86_400;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The local calendar day (counted from 1970) of `unix`, `tz` seconds east of UTC.
fn local_day(unix: u64, tz: i64) -> i64 {
    i64::try_from(unix)
        .unwrap_or(i64::MAX)
        .saturating_add(tz)
        .div_euclid(DAY)
}

/// (year, day and month in words) of `unix` in local time.
fn day_words(unix: u64, tz: i64) -> (i64, String) {
    // (Whatever a server says: the calendar stays within a few thousand years.)
    let local = (local_day(unix, tz).clamp(0, 3_000_000) * DAY) as u64;
    let (y, m, d, ..) = civil(local);
    let month = MONTHS[(m.clamp(1, 12) - 1) as usize];
    (y, format!("{d} {month}"))
}

/// `3 March 2026`.
pub fn date(unix: u64, tz: i64) -> String {
    let (y, day) = day_words(unix, tz);
    format!("{day} {y}")
}

/// When somebody was last here, at `at`, as one says it at `now` (both on the server's clock,
/// Unix seconds; `tz`: seconds our local time is east of UTC, so "yesterday" is ours).
pub fn last_seen(at: u64, now: u64, tz: i64) -> String {
    if at == 0 {
        return "some time ago".into();
    }
    // The server's clock was put back since: a little is "today", more is anybody's guess.
    if at > now {
        return if at - now < DAY as u64 {
            "today"
        } else {
            "some time ago"
        }
        .into();
    }
    match local_day(now, tz) - local_day(at, tz) {
        ..=0 => "today".into(),
        1 => "yesterday".into(),
        n @ 2..=13 => format!("{n} days ago"),
        _ => {
            let (then, day) = day_words(at, tz);
            if then == day_words(now, tz).0 {
                format!("on {day}")
            } else {
                format!("on {day} {then}")
            }
        }
    }
}

/// What the server does with this world.
pub fn about(state: StoreState) -> &'static str {
    match state {
        StoreState::Kept => "This world is kept on the server. It goes on while nobody is here.",
        StoreState::Off => {
            "This server doesn't keep worlds: this one is gone when the last player leaves. \
             Your character is saved on your own machine either way."
        }
        StoreState::Trouble => {
            "This world is kept on the server, but its disk takes nothing at the moment. You can \
             play on: the server keeps trying, and what happens until then is lost if it stops."
        }
        StoreState::Full => {
            "This server keeps as many worlds as it may, and this isn't one of them: it is gone \
             when the last player leaves. Your character is saved on your own machine either way."
        }
        StoreState::Unreadable => {
            "The server can't read what it kept of this world. It left the files alone; what \
             happens now is gone when the last player leaves. Whoever runs the server can help."
        }
    }
}

/// The same for a world hosted from inside a game, ours or a friend's, where it is different: there
/// the server is somebody's computer, and stops with their game.
pub fn about_hosted(state: StoreState) -> &'static str {
    match state {
        StoreState::Kept => {
            "This world is kept on the host's computer. It is open only while they host it."
        }
        StoreState::Off => {
            "This world isn't kept: it is gone when the host stops. Your character is saved on \
             your own machine either way."
        }
        s => about(s),
    }
}

/// Said once on joining a world its server means to keep and doesn't. (Not on a server that
/// keeps none: that is how it is there, and the World page says so.)
pub fn on_joining(state: StoreState) -> Option<&'static str> {
    match state {
        StoreState::Kept | StoreState::Off => None,
        StoreState::Trouble => Some("The server can't save this world at the moment"),
        StoreState::Full => {
            Some("This world isn't kept: the server has as many as it may. See World in the menu")
        }
        StoreState::Unreadable => {
            Some("The server can't read this world's files: it isn't kept now")
        }
    }
}

/// Text of a stranger for one line: no control characters, at most `max` characters.
fn one_line(raw: &str, max: usize) -> String {
    raw.chars().filter(|c| !c.is_control()).take(max).collect()
}

/// One player in the list.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Row {
    pub name: String,
    /// Combat level and title, as far as known.
    pub detail: String,
    /// "here now", "you", or when they were last here.
    pub seen: String,
    pub here: bool,
    pub look: Option<Appearance>,
}

/// Everything the page shows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct View {
    pub title: String,
    pub state: StoreState,
    pub about: &'static str,
    /// Since when, and whether it has a password. May be empty.
    pub notes: String,
    /// The line over the list.
    pub count: String,
    pub rows: Vec<Row>,
    /// Offer [`LOCK`]: we founded this world, it has no password, and we typed one to get in.
    pub can_lock: bool,
}

/// What the button says that gives the world the password typed on joining. (By itself that only
/// happens when the join founds the world: a server at another address could have led us here.)
pub const LOCK: &str = "Set the password you typed";

/// What a [`View`] is made of.
pub struct Known<'a> {
    pub code: &'a str,
    pub info: StoreInfo,
    /// The server's last answer, if it has answered yet.
    pub page: Option<&'a WorldPage>,
    /// Everybody in the world right now.
    pub party: Vec<&'a PartyMember>,
    /// Who we are ([`PublicId::NONE`]: nobody the server keeps).
    pub me: PublicId,
    pub my_id: Option<PlayerId>,
    pub my_name: &'a str,
    /// We typed a password to get in (one a server takes).
    pub typed_password: bool,
    pub now: u64,
    pub tz: i64,
}

/// The page for what is known now. Who is here comes from the party, which is always up to date;
/// the server's answer may be some seconds old.
pub fn view(k: &Known) -> View {
    let kept = matches!(k.info.state, StoreState::Kept | StoreState::Trouble);
    let locked = k.page.is_some_and(|p| p.locked);
    let mut notes = Vec::new();
    if kept && k.info.since > 0 {
        notes.push(format!("Since {}", date(k.info.since, k.tz)));
    }
    if locked {
        notes.push("Has a password".to_owned());
    } else if k.typed_password && (k.page.is_some() || !kept) {
        // Whoever typed one believes the world is locked.
        notes.push("Has no password: anyone with the code can join".to_owned());
    }
    let players: &[KnownPlayer] = k.page.map_or(&[], |p| &p.players);
    let rows = rows(k, players);
    let here = rows.iter().filter(|r| r.here).count();
    View {
        can_lock: kept && !locked && k.typed_password && k.page.is_some_and(|p| p.founder),
        title: format!("World '{}'", k.code),
        state: k.info.state,
        about: about(k.info.state),
        notes: notes.join("  -  "),
        count: if kept && k.page.is_none() {
            "Asking who belongs here...".to_owned()
        } else if kept {
            let n = players.len();
            let belong = if n == 1 {
                "player belongs"
            } else {
                "players belong"
            };
            format!("{n} {belong} here, {here} here now")
        } else {
            format!("{here} here now")
        },
        rows,
    }
}

fn rows(k: &Known, players: &[KnownPlayer]) -> Vec<Row> {
    let here_now: BTreeMap<PublicId, &PartyMember> = k
        .party
        .iter()
        .filter(|m| !m.who.is_none())
        .map(|m| (m.who, *m))
        .collect();
    let mut listed = BTreeSet::new();
    // (Ours first, then who is here, then who was here last.)
    let mut out: Vec<(u8, u64, Row)> = Vec::new();
    for p in players {
        if !listed.insert(p.who) {
            continue;
        }
        let me = !k.me.is_none() && p.who == k.me;
        let here = me || here_now.contains_key(&p.who);
        let mut detail = Vec::new();
        if p.level > 0 {
            detail.push(format!("Combat {}", p.level));
        }
        let title = one_line(p.title.trim(), 40);
        if !title.is_empty() {
            detail.push(title);
        }
        let row = Row {
            // (The name they go by now, if it changed since.)
            name: one_line(
                here_now.get(&p.who).map_or(&p.name, |m| &m.name),
                MAX_NAME_LEN,
            ),
            detail: detail.join("  -  "),
            seen: if me {
                "you".into()
            } else if here {
                "here now".into()
            } else {
                last_seen(p.last_seen, k.now, k.tz)
            },
            here,
            look: p.look.clone(),
        };
        let rank = if me { 0 } else { u8::from(!here) + 1 };
        out.push((rank, u64::MAX - p.last_seen, row));
    }
    // Who is here without being kept: everybody where nothing is kept, else those whose game
    // sent no key.
    for m in &k.party {
        if !m.who.is_none() && !listed.insert(m.who) {
            continue;
        }
        let me = Some(m.id) == k.my_id;
        out.push((
            if me { 0 } else { 1 },
            0,
            Row {
                name: one_line(&m.name, MAX_NAME_LEN),
                seen: if me { "you" } else { "here now" }.into(),
                here: true,
                ..Default::default()
            },
        ));
    }
    if out.is_empty() {
        out.push((
            0,
            0,
            Row {
                name: one_line(k.my_name, MAX_NAME_LEN),
                seen: "you".into(),
                here: true,
                ..Default::default()
            },
        ));
    }
    out.sort_by_key(|(rank, ago, _)| (*rank, *ago));
    out.into_iter().map(|(.., r)| r).collect()
}

/// The code in what was typed as the world (`code#password`): all that may be shown or logged.
pub fn code_of(typed: &str) -> &str {
    typed.split_once('#').map_or(typed, |(code, _)| code)
}

/// The password in it, if any.
pub fn password_of(typed: &str) -> Option<&str> {
    typed
        .split_once('#')
        .map(|(_, p)| p.trim())
        .filter(|p| !p.is_empty())
}

/// The password in it that is for the world `code`, where the player got to: none if they named
/// another one, whose password is nobody's business there. (No code typed: whichever is there.)
pub fn password_for<'a>(typed: &'a str, code: &str) -> Option<&'a str> {
    let named = code_of(typed).trim();
    let meant = named.is_empty() || normalize_world_code(named) == code;
    password_of(typed).filter(|_| meant)
}

/// The field with a new code: a password typed since `last` (the world joined before) stays; the
/// one of that other world doesn't lock the new one.
pub fn with_new_code(field: &str, last: &str, code: &str) -> String {
    match password_of(field) {
        Some(p) if field.trim() != last.trim() => format!("{code}#{p}"),
        _ => code.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-22 05:12:03 UTC.
    const NOW: u64 = 1_797_916_323;
    const H: u64 = 3600;
    const D: u64 = 86_400;

    #[test]
    fn a_password_is_for_the_world_it_was_typed_with() {
        assert_eq!(password_for("Amber Moth#hush", "amber-moth"), Some("hush"));
        assert_eq!(password_for("#hush", "amber-moth"), Some("hush"));
        assert_eq!(password_for("amber-moth#hush", "h-0123"), None);
        assert_eq!(password_for("amber-moth", "amber-moth"), None);
    }

    #[test]
    fn a_hosted_world_is_not_on_a_server_that_goes_on() {
        let kept = about_hosted(StoreState::Kept);
        assert!(kept.contains("only while they host it"), "{kept}");
        assert!(about_hosted(StoreState::Off).contains("when the host stops"));
        assert_eq!(about_hosted(StoreState::Full), about(StoreState::Full));
    }

    #[test]
    fn last_seen_in_words() {
        for (ago, words) in [
            (0, "today"),
            (5 * H, "today"),
            (6 * H, "yesterday"),
            (D, "yesterday"),
            (2 * D, "2 days ago"),
            (5 * D, "5 days ago"),
            (13 * D, "13 days ago"),
            (14 * D, "on 8 December"),
            (294 * D, "on 3 March"),
            (400 * D, "on 17 November 2025"),
        ] {
            assert_eq!(last_seen(NOW - ago, NOW, 0), words, "{ago}");
        }
    }

    #[test]
    fn a_day_begins_at_our_own_midnight() {
        // 05:12 UTC is 00:12 five hours west: an hour ago was yesterday there.
        assert_eq!(last_seen(NOW - H, NOW, -5 * 3600), "yesterday");
        assert_eq!(last_seen(NOW - H, NOW, 0), "today");
        // And six hours ago was still today far enough east.
        assert_eq!(last_seen(NOW - 6 * H, NOW, 10 * 3600), "today");
    }

    #[test]
    fn clocks_that_are_off() {
        assert_eq!(last_seen(NOW + 90, NOW, 0), "today");
        assert_eq!(last_seen(NOW + 40 * D, NOW, 0), "some time ago");
        assert_eq!(last_seen(0, NOW, 0), "some time ago");
        assert_eq!(last_seen(5, 0, 0), "today");
        // Nonsense from a server neither panics nor fills the screen.
        for at in [1, u64::MAX, i64::MAX as u64] {
            for now in [0, NOW, u64::MAX, i64::MAX as u64] {
                for tz in [-50_000, 0, 50_000, i64::MAX, i64::MIN] {
                    assert!(last_seen(at, now, tz).len() < 30);
                    assert!(date(at, tz).len() < 20);
                }
            }
        }
    }

    #[test]
    fn dates() {
        assert_eq!(date(NOW, 0), "22 December 2026");
        assert_eq!(date(1_772_496_000, 0), "3 March 2026");
        assert_eq!(date(1_772_496_000, -3600), "2 March 2026");
    }

    fn member(id: u32, name: &str, who: u64) -> PartyMember {
        PartyMember {
            id: PlayerId(id),
            name: name.into(),
            zone: "hub".into(),
            who: PublicId(who),
        }
    }

    fn known(who: u64, name: &str, ago: u64) -> KnownPlayer {
        KnownPlayer {
            who: PublicId(who),
            name: name.into(),
            last_seen: NOW - ago,
            level: 7,
            title: "Lampwright".into(),
            ..Default::default()
        }
    }

    fn base<'a>(
        state: StoreState,
        page: Option<&'a WorldPage>,
        party: Vec<&'a PartyMember>,
    ) -> Known<'a> {
        Known {
            code: "amber-moth-12",
            info: StoreInfo {
                state,
                since: 1_772_496_000,
                ..Default::default()
            },
            page,
            party,
            me: PublicId(1),
            my_id: Some(PlayerId(1)),
            my_name: "Ann",
            typed_password: false,
            now: NOW,
            tz: 0,
        }
    }

    #[test]
    fn a_kept_world_lists_who_is_here_first() {
        let page = WorldPage {
            players: vec![
                known(3, "Cid", H),
                known(1, "Ann", 2 * H),
                known(4, "Dot", 9 * D),
                known(2, "Bea", 3 * D),
            ],
            locked: true,
            ..Default::default()
        };
        let (me, bea, ghost) = (
            member(1, "Ann", 1),
            member(2, "Bee", 2),
            member(3, "Guest", 0),
        );
        let v = view(&base(
            StoreState::Kept,
            Some(&page),
            vec![&me, &bea, &ghost],
        ));
        let list: Vec<(&str, &str)> = v
            .rows
            .iter()
            .map(|r| (r.name.as_str(), r.seen.as_str()))
            .collect();
        assert_eq!(
            list,
            [
                ("Ann", "you"),
                ("Guest", "here now"),
                ("Bee", "here now"),
                ("Cid", "today"),
                ("Dot", "9 days ago"),
            ]
        );
        assert_eq!(v.count, "4 players belong here, 3 here now");
        assert_eq!(v.notes, "Since 3 March 2026  -  Has a password");
        assert_eq!(v.rows[3].detail, "Combat 7  -  Lampwright");
    }

    #[test]
    fn only_a_founder_who_typed_a_password_is_offered_to_set_it() {
        for n in 0..32u8 {
            let has = |bit: u8| n & (1 << bit) != 0;
            let page = WorldPage {
                founder: has(0),
                locked: has(1),
                ..Default::default()
            };
            let state = if has(3) {
                StoreState::Kept
            } else {
                StoreState::Off
            };
            let mut k = base(state, has(4).then_some(&page), vec![]);
            k.typed_password = has(2);
            let want = has(0) && !has(1) && has(2) && has(3) && has(4);
            assert_eq!(view(&k).can_lock, want, "{n:05b}");
        }
    }

    #[test]
    fn a_world_that_is_not_kept_lists_who_is_here() {
        let (me, bea) = (member(1, "Ann", 1), member(2, "Bea", 2));
        let mut k = base(StoreState::Off, None, vec![&bea, &me]);
        k.typed_password = true;
        let v = view(&k);
        assert_eq!(v.count, "2 here now");
        assert_eq!(v.rows[0].seen, "you");
        assert_eq!(v.notes, "Has no password: anyone with the code can join");
        assert!(v.about.contains("doesn't keep worlds"));
    }

    #[test]
    fn before_the_answer_nothing_is_claimed() {
        let me = member(1, "Ann", 1);
        let mut k = base(StoreState::Kept, None, vec![&me]);
        k.typed_password = true;
        let v = view(&k);
        assert_eq!(v.count, "Asking who belongs here...");
        assert_eq!(v.notes, "Since 3 March 2026");
    }

    #[test]
    fn names_of_strangers_stay_on_their_line() {
        let page = WorldPage {
            players: vec![known(9, &"W\n".repeat(50), 0)],
            ..Default::default()
        };
        let v = view(&base(StoreState::Kept, Some(&page), vec![]));
        assert_eq!(v.rows[0].name, "W".repeat(MAX_NAME_LEN));
    }

    #[test]
    fn the_world_field() {
        assert_eq!(code_of("moth#hush"), "moth");
        assert_eq!(code_of("moth"), "moth");
        assert_eq!(password_of("moth#hu#sh "), Some("hu#sh"));
        assert_eq!(password_of("moth# "), None);
        assert_eq!(password_of("moth"), None);
        assert_eq!(with_new_code("moth#hush", "public", "new-1"), "new-1#hush");
        assert_eq!(with_new_code("moth#hush", "moth#hush", "new-1"), "new-1");
        assert_eq!(with_new_code("moth", "public", "new-1"), "new-1");
    }

    #[test]
    fn only_a_world_that_should_be_kept_and_is_not_is_worth_a_line_on_joining() {
        use StoreState as S;
        for (s, said) in [
            (S::Kept, false),
            (S::Off, false),
            (S::Trouble, true),
            (S::Full, true),
            (S::Unreadable, true),
        ] {
            assert_eq!(on_joining(s).is_some(), said, "{s:?}");
        }
    }
}
