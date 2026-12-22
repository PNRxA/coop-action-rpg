//! Tab completion: what could stand at the cursor of a console line.

use super::names::{Named, Names};
use super::parse::{quoted, words};
use super::registry::{Kind, Spec};

/// What Tab offers.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Completion {
    /// Where the word being completed starts (bytes).
    pub start: usize,
    pub options: Vec<Named>,
    /// The usage line of the command being typed.
    pub usage: Option<String>,
}

impl Completion {
    /// `line` with option `i` in place of the word being typed, and a space after it.
    pub fn apply(&self, line: &str, i: usize) -> String {
        match self.options.get(i) {
            Some(o) => format!("{}{} ", &line[..self.start], quoted(&o.id)),
            None => line.to_owned(),
        }
    }

    /// The longest start all options share (what the first Tab types out).
    pub fn common(&self) -> String {
        let mut it = self.options.iter().map(|o| o.id.as_str());
        let mut p = it.next().unwrap_or_default().to_owned();
        for o in it {
            while !o.starts_with(&p) {
                p.pop();
            }
        }
        p
    }
}

fn matches(list: impl Iterator<Item = Named>, typed: &str) -> Vec<Named> {
    let t = typed.to_ascii_lowercase();
    let (mut starts, mut holds) = (Vec::new(), Vec::new());
    for n in list {
        let id = n.id.to_ascii_lowercase();
        let label = n.label.to_ascii_lowercase();
        if id.starts_with(&t) {
            starts.push(n);
        } else if id.contains(&t) || label.contains(&t) {
            holds.push(n);
        }
    }
    if starts.is_empty() { holds } else { starts }
}

/// Completes the end of `line` (the last command of it, after any `;`).
pub fn complete(line: &str, specs: &[Spec], names: &Names, aliases: &[String]) -> Completion {
    // Only the command being typed: the part after the last `;` outside quotes.
    let mut from = 0;
    let mut quote = false;
    for (i, c) in line.char_indices() {
        match c {
            '"' => quote = !quote,
            ';' if !quote => from = i + 1,
            _ => {}
        }
    }
    let cmd = &line[from..];
    let w = words(cmd);
    let fresh = !quote && (cmd.is_empty() || cmd.ends_with(char::is_whitespace));
    let at = if fresh {
        w.len()
    } else {
        w.len().saturating_sub(1)
    };
    let typed = if fresh {
        ""
    } else {
        w.last().map_or("", |w| w.text.as_str())
    };
    let start = from
        + if fresh {
            cmd.len()
        } else {
            w.last().map_or(0, |w| w.start)
        };
    if at == 0 {
        let list = specs
            .iter()
            .map(|s| Named::new(s.name, s.about))
            .chain(aliases.iter().map(|a| Named::new(a, "alias")));
        let t = typed.to_ascii_lowercase();
        let options = list.filter(|n| n.id.starts_with(&t)).collect();
        return Completion {
            start,
            options,
            usage: None,
        };
    }
    let Some(spec) = specs.iter().find(|s| s.is(&w[0].text)) else {
        return Completion {
            start,
            ..Default::default()
        };
    };
    let usage = Some(spec.usage());
    let arg = match spec.args.get(at - 1) {
        Some(a) => a,
        None => {
            return Completion {
                start,
                options: Vec::new(),
                usage,
            };
        }
    };
    let words_of = |l: &[&str]| -> Vec<Named> { l.iter().map(|x| Named::new(*x, "")).collect() };
    // The zone of an entry point may have been typed by its label or start.
    let before = (at >= 2).then(|| {
        let prev = &w[at - 1].text;
        match spec.args[at - 2].kind {
            Kind::Name(d) | Kind::NameOr(d, _) => {
                match super::names::find(names.list(d, None), prev) {
                    super::names::Found::One(id) => id,
                    _ => prev.clone(),
                }
            }
            _ => prev.clone(),
        }
    });
    let list: Vec<Named> = match arg.kind {
        Kind::Name(d) | Kind::TextLike(d) => names.list(d, before.as_deref()).to_vec(),
        Kind::NameOr(d, l) => {
            let mut v = words_of(l);
            v.extend_from_slice(names.list(d, before.as_deref()));
            v
        }
        Kind::Word(l) => words_of(l),
        Kind::OnOff => words_of(&["on", "off"]),
        Kind::Int(..) | Kind::Num(..) | Kind::Text | Kind::Rest => Vec::new(),
    };
    Completion {
        start,
        options: matches(list.into_iter(), typed),
        usage,
    }
}

#[cfg(test)]
mod tests {
    use super::super::registry::{Domain, Section, opt, req};
    use super::*;

    const SPECS: &[Spec] = &[
        Spec::new("tp", Section::Travel, "Go").args(&[
            req("zone", Kind::Name(Domain::Zone)),
            opt("entry", Kind::Name(Domain::Entry)),
        ]),
        Spec::new("timescale", Section::World, "Speed").args(&[req("x", Kind::Num(0.0, 4.0))]),
        Spec::new("god", Section::Character, "No damage").args(&[opt("on", Kind::OnOff)]),
        Spec::new("skill", Section::Character, "Set").args(&[
            req("skill", Kind::NameOr(Domain::Skill, &["all"])),
            req("n", Kind::Int(1, 60)),
        ]),
    ];

    fn names() -> Names {
        let mut n = Names::default();
        n.set(
            Domain::Zone,
            vec![
                Named::new("hub", "Lanternrest"),
                Named::new("glimmer_hall", "Glimmerdeep Hall"),
                Named::new("glimmer_pools", "Echoing Pools"),
            ],
        );
        n.set(Domain::Skill, vec![Named::new("stride", "Stride")]);
        n.set_entries(
            "hub",
            vec![Named::new("spawn", ""), Named::new("shrine", "")],
        );
        n
    }

    fn ids(line: &str) -> Vec<String> {
        complete(line, SPECS, &names(), &["tour".into()])
            .options
            .into_iter()
            .map(|o| o.id)
            .collect()
    }

    #[test]
    fn commands_and_aliases_complete_first() {
        assert_eq!(ids("t"), ["tp", "timescale", "tour"]);
        assert_eq!(ids("").len(), 5);
        assert_eq!(ids("god on; ti"), ["timescale"]);
    }

    #[test]
    fn arguments_complete_from_their_lists() {
        assert_eq!(ids("tp gl"), ["glimmer_hall", "glimmer_pools"]);
        assert_eq!(ids("tp echo"), ["glimmer_pools"]);
        assert_eq!(ids("tp hub "), ["spawn", "shrine"]);
        assert_eq!(ids("tp lanternrest sp"), ["spawn"]);
        assert_eq!(ids("god "), ["on", "off"]);
        assert_eq!(ids("skill "), ["all", "stride"]);
        assert!(ids("timescale ").is_empty());
        assert!(ids("nope x").is_empty());
        assert!(ids("god on x").is_empty());
    }

    #[test]
    fn applying_replaces_the_word_being_typed() {
        let line = "god; tp gl";
        let c = complete(line, SPECS, &names(), &[]);
        assert_eq!(c.common(), "glimmer_");
        assert_eq!(c.apply(line, 1), "god; tp glimmer_pools ");
        assert_eq!(c.usage.as_deref(), Some("tp <zone> [entry]"));
        assert_eq!(c.apply(line, 9), line);
    }
}
