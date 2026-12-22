//! Splitting what was typed into commands and words, aliases, and checking the words against a
//! command's arguments. Errors say what was expected.

use std::collections::BTreeMap;

use super::names::{Found, Named, Names, find};
use super::registry::{Args, Domain, Kind, Spec, Val};

/// Longest line another client's console may send us.
pub const MAX_NET_LINE: usize = 200;

/// A word and where it is on the line (bytes, quotes included).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    pub start: usize,
    pub end: usize,
}

/// Splits a script or a console line into commands: at `;` and line ends outside quotes, without
/// `#` comments (at the start of a word) and empty commands.
pub fn split_commands(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quote = false;
    let mut comment = false;
    for c in text.chars() {
        match c {
            '\n' => {
                comment = false;
                quote = false;
                out.push(std::mem::take(&mut cur));
            }
            _ if comment => {}
            '"' => {
                quote = !quote;
                cur.push(c);
            }
            ';' if !quote => out.push(std::mem::take(&mut cur)),
            '#' if !quote && (cur.is_empty() || cur.ends_with(char::is_whitespace)) => {
                comment = true;
            }
            '\r' => {}
            _ => cur.push(c),
        }
    }
    out.push(cur);
    out.into_iter()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect()
}

/// The words of one command; `"two words"` is one.
pub fn words(line: &str) -> Vec<Word> {
    let mut out: Vec<Word> = Vec::new();
    let mut cur: Option<Word> = None;
    let mut quote = false;
    for (i, c) in line.char_indices() {
        if c.is_whitespace() && !quote {
            if let Some(mut w) = cur.take() {
                w.end = i;
                out.push(w);
            }
            continue;
        }
        let w = cur.get_or_insert(Word {
            text: String::new(),
            start: i,
            end: line.len(),
        });
        if c == '"' {
            quote = !quote;
        } else {
            w.text.push(c);
        }
    }
    out.extend(cur);
    out
}

/// Quotes a word if it needs it (menu rows and completion build lines with this).
pub fn quoted(s: &str) -> String {
    if s.is_empty() || s.contains([' ', ';', '#']) {
        format!("\"{s}\"")
    } else {
        s.to_owned()
    }
}

/// Replaces an alias at the start of `line` (aliases may use aliases, not themselves). The
/// result may hold several commands.
pub fn expand(line: &str, aliases: &BTreeMap<String, String>) -> Vec<String> {
    fn go(
        line: &str,
        aliases: &BTreeMap<String, String>,
        used: &mut Vec<String>,
        out: &mut Vec<String>,
    ) {
        let name = words(line).first().map(|w| w.text.clone());
        if let Some(name) = name
            && !used.contains(&name)
            && out.len() < 100
            && let Some(body) = aliases.get(&name)
        {
            let rest = line[words(line)[0].end..].trim();
            let cmds = split_commands(body);
            let last = cmds.len();
            used.push(name);
            for (i, c) in cmds.iter().enumerate() {
                // What follows the alias goes to its last command.
                let c = if i + 1 == last && !rest.is_empty() {
                    format!("{c} {rest}")
                } else {
                    c.clone()
                };
                go(&c, aliases, used, out);
            }
            used.pop();
        } else {
            out.push(line.to_owned());
        }
    }
    let mut out = Vec::new();
    go(line, aliases, &mut Vec::new(), &mut out);
    out
}

fn bad(spec: &Spec, why: String) -> String {
    format!("{}: {why}. Usage: {}", spec.name, spec.usage())
}

/// "expected ..." for a name nothing resembles: a short list in full.
fn expected(d: Domain, list: &[Named]) -> String {
    let ids: Vec<&str> = list.iter().map(|n| n.id.as_str()).collect();
    match ids.len() {
        0 => d.noun().to_owned(),
        1..=8 => format!("{}: {}", d.noun(), ids.join(", ")),
        _ => format!("{} (Tab lists them)", d.noun()),
    }
}

/// Checks the words after a command's name against its arguments.
pub fn check(spec: &Spec, line: &str, names: &Names) -> Result<Args, String> {
    let w = words(line);
    let w = w.get(1..).unwrap_or(&[]);
    let mut args = Args::default();
    let mut before: Option<String> = None;
    let mut used = 0;
    for a in spec.args {
        if a.kind == Kind::Rest {
            if let Some(first) = w.get(used) {
                // One quoted text is that text; anything else as typed.
                let text = if w.len() == used + 1 {
                    first.text.clone()
                } else {
                    line[first.start..].trim().to_owned()
                };
                args.0.push((a.name, Val::Str(text)));
                used = w.len();
            } else if !a.optional {
                return Err(bad(spec, format!("`{}` is missing", a.name)));
            }
            continue;
        }
        let Some(word) = w.get(used) else {
            if a.optional {
                break;
            }
            return Err(bad(spec, format!("`{}` is missing", a.name)));
        };
        let t = word.text.as_str();
        let v = match a.kind {
            Kind::Int(lo, hi) => match t.parse::<i64>() {
                Ok(v) if (lo..=hi).contains(&v) => Ok(Val::Int(v)),
                _ => Err(format!("a whole number from {lo} to {hi}")),
            },
            Kind::Num(lo, hi) => match t.parse::<f32>() {
                Ok(v) if v.is_finite() && (lo..=hi).contains(&v) => Ok(Val::Num(v)),
                _ => Err(format!("a number from {lo} to {hi}")),
            },
            Kind::OnOff => match t.to_ascii_lowercase().as_str() {
                "on" | "1" | "true" | "yes" => Ok(Val::Flag(true)),
                "off" | "0" | "false" | "no" => Ok(Val::Flag(false)),
                _ => Err("on or off".to_owned()),
            },
            Kind::Word(list) => list
                .iter()
                .find(|x| x.eq_ignore_ascii_case(t))
                .map(|x| Val::Str((*x).to_owned()))
                .ok_or_else(|| list.join(", ")),
            Kind::NameOr(_, list) if list.iter().any(|x| x.eq_ignore_ascii_case(t)) => {
                Ok(Val::Str(t.to_ascii_lowercase()))
            }
            Kind::Name(d) | Kind::NameOr(d, _) => match find(names.list(d, before.as_deref()), t) {
                Found::One(id) => Ok(Val::Str(id)),
                Found::Many(ids) => {
                    let more = if ids.len() > 6 { ", ..." } else { "" };
                    let ids = ids[..ids.len().min(6)].join(", ");
                    return Err(format!(
                        "{}: `{t}` could be {ids}{more}: type more of it (or press Tab)",
                        spec.name
                    ));
                }
                Found::None(near) => Err(if near.is_empty() {
                    expected(d, names.list(d, before.as_deref()))
                } else {
                    format!("{} (did you mean {}?)", d.noun(), near.join(" or "))
                }),
            },
            Kind::Text | Kind::TextLike(_) => Ok(Val::Str(t.to_owned())),
            Kind::Rest => unreachable!("handled above"),
        };
        match v {
            Ok(v) => {
                if let Val::Str(s) = &v {
                    before = Some(s.clone());
                }
                args.0.push((a.name, v));
                used += 1;
            }
            Err(expected) => {
                return Err(bad(
                    spec,
                    format!("`{}` can't be `{t}`: expected {expected}", a.name),
                ));
            }
        }
    }
    if let Some(extra) = w.get(used) {
        return Err(bad(
            spec,
            format!("nothing more expected at `{}`", extra.text),
        ));
    }
    Ok(args)
}

#[cfg(test)]
mod tests {
    use super::super::registry::{Section, opt, req};
    use super::*;

    fn names() -> Names {
        let mut n = Names::default();
        n.set(
            Domain::Zone,
            vec![
                Named::new("hub", "Lanternrest"),
                Named::new("rootwound", "Rootwound Terrace"),
                Named::new("root_cellar", "Root Cellar"),
            ],
        );
        n.set_entries(
            "hub",
            vec![Named::new("spawn", "Start"), Named::new("1", "Exit 1")],
        );
        n
    }

    const TP: Spec = Spec::new("tp", Section::Travel, "Go").args(&[
        req("zone", Kind::Name(Domain::Zone)),
        opt("entry", Kind::Name(Domain::Entry)),
    ]);

    #[test]
    fn scripts_split_outside_quotes_and_comments() {
        assert_eq!(
            split_commands("god on; say \"a; b\" # note; no\n\n  tp hub ;;\r\n#all\nx#y"),
            ["god on", "say \"a; b\"", "tp hub", "x#y"]
        );
        // An open quote ends with its line: one bad line doesn't swallow a script.
        assert_eq!(split_commands("say \"a\ntp hub"), ["say \"a", "tp hub"]);
    }

    #[test]
    fn words_keep_quoted_text_together() {
        let w = words("give \"Short Blade\"  3");
        let t: Vec<&str> = w.iter().map(|w| w.text.as_str()).collect();
        assert_eq!(t, ["give", "Short Blade", "3"]);
        assert_eq!((w[1].start, w[1].end), (5, 18));
        assert!(words("   ").is_empty());
        assert_eq!(words("a \"\"")[1].text, "");
    }

    #[test]
    fn arguments_are_checked_and_errors_say_what_was_expected() {
        let n = names();
        let a = check(&TP, "tp Lanternrest 1", &n).unwrap();
        assert_eq!((a.need("zone"), a.str("entry")), ("hub", Some("1")));
        assert_eq!(check(&TP, "tp hub", &n).unwrap().str("entry"), None);
        for (line, want) in [
            ("tp", "`zone` is missing"),
            ("tp hbu", "did you mean hub?"),
            ("tp root", "could be rootwound, root_cellar"),
            ("tp hub 9", "an entry point of that zone"),
            ("tp hub 1 x", "nothing more expected at `x`"),
        ] {
            let e = check(&TP, line, &n).unwrap_err();
            assert!(e.contains(want), "{line}: {e}");
        }
        const NUM: Spec = Spec::new("level", Section::Character, "x").args(&[
            req("n", Kind::Int(1, 60)),
            opt("x", Kind::Num(0.0, 1.0)),
            opt("on", Kind::OnOff),
        ]);
        assert_eq!(
            check(&NUM, "level 5 0.5 off", &n).unwrap().int("n"),
            Some(5)
        );
        for bad in [
            "level 0",
            "level x",
            "level 61",
            "level 5 nan",
            "level 5 0.5 maybe",
        ] {
            assert!(
                check(&NUM, bad, &n).unwrap_err().contains("expected"),
                "{bad}"
            );
        }
    }

    #[test]
    fn rest_takes_the_line_as_typed() {
        const S: Spec = Spec::new("alias", Section::Console, "x")
            .args(&[req("name", Kind::Text), opt("line", Kind::Rest)]);
        let n = Names::default();
        let line = |l| check(&S, l, &n).unwrap().str("line").map(str::to_owned);
        assert_eq!(
            line("alias a give \"b c\" 2").as_deref(),
            Some("give \"b c\" 2")
        );
        assert_eq!(
            line("alias a \"god; tp hub\"").as_deref(),
            Some("god; tp hub")
        );
        assert_eq!(line("alias a"), None);
    }

    #[test]
    fn aliases_expand_without_looping() {
        let a: BTreeMap<String, String> = [
            ("go", "god on; tp"),
            ("loop", "loop; heal"),
            ("x", "y"),
            ("y", "x"),
        ]
        .map(|(k, v)| (k.to_owned(), v.to_owned()))
        .into();
        assert_eq!(expand("go hub", &a), ["god on", "tp hub"]);
        assert_eq!(expand("loop", &a), ["loop", "heal"]);
        assert_eq!(expand("x 1", &a), ["x 1"]);
        assert_eq!(expand("tp hub", &a), ["tp hub"]);
    }
}
