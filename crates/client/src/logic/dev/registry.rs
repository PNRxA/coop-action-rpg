//! What a command looks like: its name, arguments, help and co-op scope. The table itself is
//! built from the `COMMANDS` lists in `nodes/game/dev/` (a [`Spec`] beside the function that
//! runs it), so a command is added in one place.

/// Where a command is listed (help, docs and the dev menu's tabs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Section {
    Travel,
    Character,
    Items,
    World,
    Quests,
    Debug,
    Save,
    Network,
    /// The console itself: help, aliases, scripts.
    Console,
}

impl Section {
    pub const ALL: [Section; 9] = [
        Section::Travel,
        Section::Character,
        Section::Items,
        Section::World,
        Section::Quests,
        Section::Debug,
        Section::Save,
        Section::Network,
        Section::Console,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Section::Travel => "Travel",
            Section::Character => "Character",
            Section::Items => "Items",
            Section::World => "World",
            Section::Quests => "Quests",
            Section::Debug => "Debug",
            Section::Save => "Save",
            Section::Network => "Network",
            Section::Console => "Console",
        }
    }
}

/// What a command does when friends are connected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Only this client and its own character.
    Local,
    /// The zone's enemies: runs on the client that simulates them. Typed anywhere else, the line
    /// is sent to the zone and its authority runs it.
    Authority,
    /// Runs here and on every client in the zone.
    Zone,
    /// Refused while anyone else is in the zone (it would put this client out of step).
    Alone,
}

impl Scope {
    /// One line for help and the docs.
    pub fn describe(self) -> &'static str {
        match self {
            Scope::Local => "local: only you",
            Scope::Authority => "the zone's authority runs it (sent there if that isn't you)",
            Scope::Zone => "every client in the zone runs it",
            Scope::Alone => "only while nobody else is in your zone",
        }
    }

    /// May another client's line run this here?
    pub fn from_network(self) -> bool {
        matches!(self, Scope::Authority | Scope::Zone)
    }
}

/// A list of names an argument is picked from (`names.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Domain {
    Zone,
    /// An entry point of the zone given in the argument before it.
    Entry,
    /// Zones with a shrine.
    Shrine,
    Item,
    Furnishing,
    Cosmetic,
    /// What follows a `companion` action (depends on the action before it).
    Companion,
    Enemy,
    Boss,
    Quest,
    Deed,
    Npc,
    Hint,
    Skill,
    Ability,
    Relic,
    Event,
    Trial,
    Modifier,
    Snapshot,
    TestSave,
    /// Layers of the debug view.
    View,
    Command,
    Alias,
}

impl Domain {
    /// "expected ..." in an error.
    pub fn noun(self) -> &'static str {
        match self {
            Domain::Zone => "a zone id",
            Domain::Entry => "an entry point of that zone",
            Domain::Shrine => "a zone with a shrine",
            Domain::Item => "an item id",
            Domain::Furnishing => "a furnishing id",
            Domain::Cosmetic => "a cosmetic id",
            Domain::Companion => "what that action takes",
            Domain::Enemy => "an enemy id",
            Domain::Boss => "a boss id",
            Domain::Quest => "a quest id",
            Domain::Deed => "a deed id",
            Domain::Npc => "an NPC id",
            Domain::Hint => "a hint id",
            Domain::Skill => "a skill id",
            Domain::Ability => "an ability id",
            Domain::Relic => "a relic id",
            Domain::Event => "a world event",
            Domain::Trial => "a trial",
            Domain::Modifier => "a modifier",
            Domain::Snapshot => "a snapshot name",
            Domain::TestSave => "a test save",
            Domain::View => "a debug layer",
            Domain::Command => "a command",
            Domain::Alias => "an alias",
        }
    }
}

/// What an argument accepts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Int(i64, i64),
    Num(f32, f32),
    /// `on` / `off`; left out, the command toggles.
    OnOff,
    /// One of these words.
    Word(&'static [&'static str]),
    /// A name from the game's data (an id, a label, or an unambiguous start of either).
    Name(Domain),
    /// A name, or one of these words (`all`).
    NameOr(Domain, &'static [&'static str]),
    /// Any one word or quoted text.
    Text,
    /// [`Kind::Text`] that completes from a list (a name that may be new).
    TextLike(Domain),
    /// Everything left on the line, as typed (last argument only).
    Rest,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Arg {
    pub name: &'static str,
    pub kind: Kind,
    pub optional: bool,
}

/// A required argument.
pub const fn req(name: &'static str, kind: Kind) -> Arg {
    Arg {
        name,
        kind,
        optional: false,
    }
}

/// An argument that may be left out.
pub const fn opt(name: &'static str, kind: Kind) -> Arg {
    Arg {
        name,
        kind,
        optional: true,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Spec {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub section: Section,
    pub args: &'static [Arg],
    pub scope: Scope,
    /// Changes the character, the account or the world: the session's first one makes a backup.
    pub cheat: bool,
    /// Needs a running play session.
    pub session: bool,
    /// One line: what it does.
    pub about: &'static str,
    /// More for `help <command>` (`""` = nothing to add).
    pub more: &'static str,
    pub examples: &'static [&'static str],
}

impl Spec {
    /// Defaults for a table entry: a local cheat in a session, no arguments.
    pub const fn new(name: &'static str, section: Section, about: &'static str) -> Self {
        Self {
            name,
            aliases: &[],
            section,
            args: &[],
            scope: Scope::Local,
            cheat: true,
            session: true,
            about,
            more: "",
            examples: &[],
        }
    }
    pub const fn args(mut self, args: &'static [Arg]) -> Self {
        self.args = args;
        self
    }
    pub const fn aliases(mut self, a: &'static [&'static str]) -> Self {
        self.aliases = a;
        self
    }
    pub const fn scope(mut self, s: Scope) -> Self {
        self.scope = s;
        self
    }
    /// Looks only: no backup, no trace on the character.
    pub const fn harmless(mut self) -> Self {
        self.cheat = false;
        self
    }
    /// Works on the title screen too.
    pub const fn anywhere(mut self) -> Self {
        self.session = false;
        self
    }
    pub const fn more(mut self, m: &'static str) -> Self {
        self.more = m;
        self
    }
    pub const fn examples(mut self, e: &'static [&'static str]) -> Self {
        self.examples = e;
        self
    }

    /// `give <item> [n]`.
    pub fn usage(&self) -> String {
        let mut s = self.name.to_owned();
        for a in self.args {
            let inner = match a.kind {
                Kind::OnOff => "on|off".to_owned(),
                Kind::Word(w) if w.len() <= 6 => w.join("|"),
                Kind::NameOr(_, w) => format!("{}|{}", a.name, w.join("|")),
                _ => a.name.to_owned(),
            };
            s.push_str(&if a.optional {
                format!(" [{inner}]")
            } else {
                format!(" <{inner}>")
            });
        }
        s
    }

    pub fn is(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
            || self.aliases.iter().any(|a| a.eq_ignore_ascii_case(name))
    }

    /// `help <command>`.
    pub fn help(&self) -> Vec<String> {
        let mut v = vec![self.usage(), format!("  {}", self.about)];
        v.extend(self.more.lines().map(|l| format!("  {l}")));
        for a in self.args {
            let what = match a.kind {
                Kind::Int(lo, hi) => format!("a whole number, {lo} to {hi}"),
                Kind::Num(lo, hi) => format!("a number, {lo} to {hi}"),
                Kind::Name(d) => d.noun().to_owned(),
                Kind::NameOr(d, w) => format!("{} or {}", d.noun(), w.join(" / ")),
                Kind::Word(w) => w.join(" / "),
                Kind::OnOff | Kind::Text | Kind::TextLike(_) | Kind::Rest => continue,
            };
            v.push(format!("  {}: {what}", a.name));
        }
        if !self.aliases.is_empty() {
            v.push(format!("  also: {}", self.aliases.join(", ")));
        }
        v.push(format!("  co-op: {}", self.scope.describe()));
        for e in self.examples {
            v.push(format!("  e.g. {e}"));
        }
        v
    }
}

/// A checked argument.
#[derive(Debug, Clone, PartialEq)]
pub enum Val {
    Int(i64),
    Num(f32),
    Flag(bool),
    Str(String),
}

/// A command's checked arguments, by name.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Args(pub Vec<(&'static str, Val)>);

impl Args {
    pub fn get(&self, name: &str) -> Option<&Val> {
        self.0.iter().find(|(n, _)| *n == name).map(|(_, v)| v)
    }
    pub fn int(&self, name: &str) -> Option<i64> {
        match self.get(name) {
            Some(Val::Int(v)) => Some(*v),
            _ => None,
        }
    }
    pub fn num(&self, name: &str) -> Option<f32> {
        match self.get(name) {
            Some(Val::Num(v)) => Some(*v),
            _ => None,
        }
    }
    /// The `on` / `off` given, else the opposite of `now`.
    pub fn toggle(&self, name: &str, now: bool) -> bool {
        match self.get(name) {
            Some(Val::Flag(v)) => *v,
            _ => !now,
        }
    }
    pub fn str(&self, name: &str) -> Option<&str> {
        match self.get(name) {
            Some(Val::Str(v)) => Some(v),
            _ => None,
        }
    }
    /// A required text argument (parsing made sure it is there).
    pub fn need(&self, name: &str) -> &str {
        self.str(name).unwrap_or_default()
    }
}

/// The problems of a command table (a unit test keeps it empty).
pub fn lint(specs: &[Spec]) -> Vec<String> {
    let mut bad = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for s in specs {
        for n in std::iter::once(&s.name).chain(s.aliases) {
            if !seen.insert(*n) {
                bad.push(format!("`{n}` is used twice"));
            }
            if n.is_empty() || n.chars().any(|c| !(c.is_ascii_lowercase() || c == '_')) {
                bad.push(format!("`{n}`: names are a-z and _"));
            }
        }
        if s.about.is_empty() || s.about.len() > 100 {
            bad.push(format!("{}: `about` is one short line", s.name));
        }
        let mut optional = false;
        for (i, a) in s.args.iter().enumerate() {
            if optional && !a.optional {
                bad.push(format!("{}: `{}` follows an optional", s.name, a.name));
            }
            optional |= a.optional;
            if a.kind == Kind::Rest && i + 1 != s.args.len() {
                bad.push(format!("{}: `{}` must be last", s.name, a.name));
            }
        }
    }
    bad
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_and_help_say_what_is_expected() {
        const S: Spec = Spec::new("give", Section::Items, "Gives an item")
            .args(&[
                req("item", Kind::Name(Domain::Item)),
                opt("n", Kind::Int(1, 99)),
            ])
            .examples(&["give red_tonic 5"]);
        assert_eq!(S.usage(), "give <item> [n]");
        let h = S.help().join("\n");
        for want in ["an item id", "1 to 99", "local", "give red_tonic 5"] {
            assert!(h.contains(want), "{want} missing from {h}");
        }
    }

    #[test]
    fn lint_finds_mistakes() {
        const A: Spec = Spec::new("a", Section::Items, "x");
        const B: Spec = A.args(&[opt("x", Kind::Text), req("y", Kind::Text)]);
        const C: Spec = A.args(&[req("x", Kind::Rest), req("y", Kind::Text)]);
        assert!(lint(&[A]).is_empty());
        assert_eq!(lint(&[A, A]).len(), 1);
        assert_eq!(lint(&[B]).len(), 1);
        assert_eq!(lint(&[C]).len(), 1);
    }

    #[test]
    fn toggles_flip_without_a_word() {
        let none = Args::default();
        assert!(none.toggle("on", false));
        assert!(!none.toggle("on", true));
        let on = Args(vec![("on", Val::Flag(true))]);
        assert!(on.toggle("on", true));
    }
}
