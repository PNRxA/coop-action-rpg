//! What is said in a zone about a treasure chart's dig (docs/CHARTS.md#on-the-wire).
//!
//! It travels as the id of a [`coop_protocol::GameEvent::HazardTriggered`]: a word for everybody in the
//! zone and for the zone itself, which nobody keeps. Games and servers that don't know charts look for a
//! crumbling ledge of that name, find none, and go on.

/// A word about a dig. `id` is the chart's own number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Said {
    /// A player has dug down to what a chart leads to, at this cell. `guards`: how many it is buried with.
    Dug {
        id: u32,
        cell: (i32, i32),
        guards: u8,
    },
    /// The zone: its guards have come up.
    Guarded { id: u32 },
    /// It lies open, for everybody who knows the chart.
    Open { id: u32 },
    /// The zone: nobody has beaten its guards, and they are back in the ground. One digs again.
    Gone { id: u32 },
}

/// Most guards one dig asks for.
pub const MAX_GUARDS: u8 = 6;

impl Said {
    pub fn id(&self) -> u32 {
        match self {
            Self::Dug { id, .. } | Self::Guarded { id } | Self::Open { id } | Self::Gone { id } => {
                *id
            }
        }
    }

    pub fn word(&self) -> String {
        match self {
            Self::Dug { id, cell, guards } => {
                format!("chart:dug:{id:x}:{}:{}:{guards}", cell.0, cell.1)
            }
            Self::Guarded { id } => format!("chart:guarded:{id:x}"),
            Self::Open { id } => format!("chart:open:{id:x}"),
            Self::Gone { id } => format!("chart:gone:{id:x}"),
        }
    }

    /// `None`: it is about something else, or can't be right.
    pub fn read(word: &str) -> Option<Self> {
        let mut p = word.strip_prefix("chart:")?.split(':');
        let what = p.next()?;
        let id = u32::from_str_radix(p.next()?, 16).ok()?;
        let said = match what {
            "dug" => {
                let mut cell = || {
                    p.next()?
                        .parse::<i32>()
                        .ok()
                        .filter(|v| (0..4096).contains(v))
                };
                let cell = (cell()?, cell()?);
                let guards = p.next()?.parse::<u8>().ok()?.min(MAX_GUARDS);
                Self::Dug { id, cell, guards }
            }
            "guarded" => Self::Guarded { id },
            "open" => Self::Open { id },
            "gone" => Self::Gone { id },
            _ => return None,
        };
        p.next().is_none().then_some(said)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_come_back_as_they_were_and_nothing_else_is_taken_for_one() {
        let all = [
            Said::Dug {
                id: u32::MAX,
                cell: (4095, 4095),
                guards: 6,
            },
            Said::Guarded { id: 0 },
            Said::Open { id: 77 },
            Said::Gone { id: 78 },
        ];
        for s in all {
            assert_eq!(Said::read(&s.word()), Some(s));
            // (A server of 0.5 leaves out ids longer than that.)
            assert!(s.word().len() <= 64);
        }
        for w in [
            "",
            "hub/crumble1",
            "chart:",
            "chart:dug:1:2:3",
            "chart:dug:1:-2:3:0",
            "chart:dug:1:2:99999:0",
            "chart:open:xyz",
            "chart:open:1:2",
            "chart:eaten:1",
        ] {
            assert_eq!(Said::read(w), None, "{w}");
        }
        assert!(matches!(
            Said::read("chart:dug:1:2:3:200"),
            Some(Said::Dug { guards: 6, .. })
        ));
    }
}
