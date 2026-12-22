//! The dev menu's rows. A row only holds a command line, so the menu can do nothing the console
//! can't, and what it shows comes from the same names ([`Names`]): new zones, items, enemies
//! and quests appear by themselves.

use super::cheats::Cheats;
use super::names::Names;
use super::registry::Section;

/// The dev menu's tabs (in order).
pub const TABS: [Section; 8] = [
    Section::Travel,
    Section::Character,
    Section::Items,
    Section::World,
    Section::Quests,
    Section::Debug,
    Section::Save,
    Section::Network,
];

#[derive(Debug, Clone, PartialEq)]
pub enum Control {
    /// A heading between rows (a biome, an item kind).
    Heading,
    /// Runs the line.
    Action,
    /// Shows on / off; runs the line (which toggles).
    Toggle(bool),
    /// Left / Right change the number; runs the line with `{}` replaced by it.
    Number {
        value: f32,
        min: f32,
        max: f32,
        step: f32,
    },
    /// Left / Right pick one of (value, label); `{}` in the line becomes the value.
    Choice {
        options: Vec<(String, String)>,
        at: usize,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// Stays the same while the menu is rebuilt (focus and picked values are kept by it).
    pub key: String,
    pub label: String,
    /// Dim text at the right (a level, a state).
    pub note: String,
    pub line: String,
    pub control: Control,
    /// Closes the menu when run (travel).
    pub closes: bool,
}

impl Row {
    pub fn heading(label: impl Into<String>) -> Self {
        let label = label.into();
        Self {
            key: format!("# {label}"),
            label,
            note: String::new(),
            line: String::new(),
            control: Control::Heading,
            closes: false,
        }
    }
    pub fn action(label: impl Into<String>, line: impl Into<String>) -> Self {
        let line = line.into();
        Self {
            key: line.clone(),
            label: label.into(),
            note: String::new(),
            line,
            control: Control::Action,
            closes: false,
        }
    }
    pub fn toggle(label: impl Into<String>, line: impl Into<String>, on: bool) -> Self {
        Self {
            control: Control::Toggle(on),
            ..Self::action(label, line)
        }
    }
    pub fn number(
        label: impl Into<String>,
        line: impl Into<String>,
        value: f32,
        (min, max, step): (f32, f32, f32),
    ) -> Self {
        Self {
            control: Control::Number {
                value: value.clamp(min, max),
                min,
                max,
                step,
            },
            ..Self::action(label, line)
        }
    }
    pub fn choice(
        label: impl Into<String>,
        line: impl Into<String>,
        options: Vec<(String, String)>,
    ) -> Self {
        Self {
            control: Control::Choice { options, at: 0 },
            ..Self::action(label, line)
        }
    }
    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.note = note.into();
        self
    }
    pub fn closing(mut self) -> Self {
        self.closes = true;
        self
    }

    /// The command line this row runs as it is set now.
    pub fn command(&self) -> String {
        match &self.control {
            Control::Number { value, .. } => {
                let v = (value * 100.0).round() / 100.0;
                self.line.replace("{}", &v.to_string())
            }
            Control::Choice { options, at } => self
                .line
                .replace("{}", options.get(*at).map_or("", |o| o.0.as_str())),
            _ => self.line.clone(),
        }
    }

    /// Left / Right on the row. Returns true if it changed.
    pub fn adjust(&mut self, dir: i32) -> bool {
        match &mut self.control {
            Control::Number {
                value,
                min,
                max,
                step,
            } => {
                let next = (*value + *step * dir as f32).clamp(*min, *max);
                let changed = next != *value;
                *value = next;
                changed
            }
            Control::Choice { options, at } if options.len() > 1 => {
                *at = (*at as i32 + dir).rem_euclid(options.len() as i32) as usize;
                true
            }
            _ => false,
        }
    }
}

/// Rows whose label, note or command holds every word of `search`, with their headings.
pub fn filter(rows: &[Row], search: &str) -> Vec<Row> {
    let want: Vec<String> = search
        .split_whitespace()
        .map(str::to_ascii_lowercase)
        .collect();
    if want.is_empty() {
        return rows.to_vec();
    }
    let mut out: Vec<Row> = Vec::new();
    let mut heading: Option<&Row> = None;
    for r in rows {
        if r.control == Control::Heading {
            heading = Some(r);
            continue;
        }
        let group = heading.map_or("", |h| h.label.as_str());
        let text = format!("{} {} {} {group}", r.label, r.note, r.line).to_ascii_lowercase();
        if want.iter().all(|w| text.contains(w)) {
            out.extend(heading.take().cloned());
            out.push(r.clone());
        }
    }
    out
}

/// What the rows show of the running game (a plain copy, so rows can be tested without it).
#[derive(Debug, Clone, Default)]
pub struct View {
    pub cheats: Cheats,
    /// In a play session (false: the title screen).
    pub playing: bool,
    pub online: bool,
    pub zone: String,
    pub combat_level: u16,
    pub coins: u32,
    pub seals: u32,
    /// Skill id -> level.
    pub skills: std::collections::BTreeMap<String, u16>,
    /// Quest id -> its state in words (`done`, `step 2/5`, `not started`).
    pub quests: std::collections::BTreeMap<String, String>,
    /// Quest id -> number of steps.
    pub quest_steps: std::collections::BTreeMap<String, usize>,
    /// Companion id -> bond level, for those the account has met; and who is out.
    pub companions: std::collections::BTreeMap<String, u8>,
    pub companion_out: Option<String>,
    /// Debug layers that are on.
    pub layers: std::collections::BTreeSet<String>,
    pub hud_off: bool,
    pub freecam: bool,
    pub perf: bool,
    /// Simulated network: latency ms, jitter ms, loss %.
    pub net: (u32, u32, u32),
    pub bots: u32,
    /// Phases of the boss in this zone (0 = none).
    pub boss_phases: u8,
}

/// The rows of a tab.
pub fn rows(tab: Section, names: &Names, view: &View) -> Vec<Row> {
    match tab {
        Section::Travel => super::menu_travel::rows(names, view),
        Section::Character => super::menu_character::rows(names, view),
        Section::Items => super::menu_items::rows(names, view),
        Section::World => super::menu_world::rows(names, view),
        Section::Quests => super::menu_quests::rows(names, view),
        Section::Debug => super::menu_debug::rows(names, view),
        Section::Save => super::menu_save::rows(names, view),
        Section::Network => super::menu_network::rows(names, view),
        Section::Console => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_become_command_lines() {
        let mut r = Row::number("Level", "level {}", 5.0, (1.0, 6.0, 1.0));
        assert_eq!(r.command(), "level 5");
        assert!(r.adjust(1));
        assert!(!r.adjust(1));
        assert_eq!(r.command(), "level 6");
        let mut c = Row::choice(
            "Hub",
            "tp hub {}",
            vec![
                ("spawn".into(), "Start".into()),
                ("1".into(), "Exit".into()),
            ],
        );
        c.adjust(-1);
        assert_eq!(c.command(), "tp hub 1");
        assert!(!Row::action("x", "y").adjust(1));
    }

    #[test]
    fn searching_keeps_headings_of_what_it_finds() {
        let rows = [
            Row::heading("Ruins"),
            Row::action("Lanternrest", "tp hub"),
            Row::heading("Crystal"),
            Row::action("Glimmerdeep Hall", "tp glimmer_hall").note("26"),
        ];
        assert_eq!(filter(&rows, "").len(), 4);
        let f = filter(&rows, "hall 26");
        assert_eq!(f.len(), 2);
        assert_eq!(f[0].label, "Crystal");
        assert_eq!(filter(&rows, "ruins")[1].label, "Lanternrest");
        assert!(filter(&rows, "nothing").is_empty());
    }
}
