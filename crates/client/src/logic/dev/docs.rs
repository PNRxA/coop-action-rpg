//! The command list of docs/DEVTOOLS.md, written from the command table. A test in
//! `nodes/game/dev/` compares it with the file, so it cannot go stale.

use super::registry::{Section, Spec};

pub const BEGIN: &str = "<!-- commands: generated, do not edit -->";
pub const END: &str = "<!-- /commands -->";

fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

/// The generated part, markers included.
pub fn commands(specs: &[Spec]) -> String {
    let mut out = format!("{BEGIN}\n");
    for sec in Section::ALL {
        let list: Vec<&Spec> = specs.iter().filter(|s| s.section == sec).collect();
        if list.is_empty() {
            continue;
        }
        out.push_str(&format!(
            "\n### {}\n\n| Command | What it does | Co-op |\n| --- | --- | --- |\n",
            sec.name()
        ));
        for s in list {
            let mut about = s.about.to_owned();
            if !s.more.is_empty() {
                about.push_str(". ");
                about.push_str(s.more);
            }
            if !s.aliases.is_empty() {
                about.push_str(&format!(" (also `{}`)", s.aliases.join("`, `")));
            }
            out.push_str(&format!(
                "| `{}` | {} | {} |\n",
                cell(&s.usage()),
                cell(&about),
                s.scope.describe()
            ));
        }
    }
    out.push_str(&format!("\n{END}"));
    out
}

/// `text` with its generated part replaced (None: no markers).
pub fn replace(text: &str, specs: &[Spec]) -> Option<String> {
    let a = text.find(BEGIN)?;
    let b = text.find(END)? + END.len();
    Some(format!("{}{}{}", &text[..a], commands(specs), &text[b..]))
}
