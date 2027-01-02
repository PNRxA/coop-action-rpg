//! Running a dialogue: which one an NPC starts, the current line (with its conditional
//! alternative text and the choices whose conditions hold), moving on and choosing. The
//! effects of shown lines and picked choices are returned to the caller, which applies them
//! (quest effects through [`QuestSave`], the rest in the game).

use super::data::{Cond, Effect, OpenScreen, QuestCatalog};
use super::state::{QuestSave, QuestWorld};

/// The dialogue an NPC starts now: the first rule whose condition holds.
pub fn pick(cat: &QuestCatalog, save: &QuestSave, npc: &str, w: &dyn QuestWorld) -> Option<String> {
    let def = cat.npc(npc)?;
    def.dialogue
        .iter()
        .find(|r| {
            r.when
                .as_ref()
                .is_none_or(|c| save.check_for(cat, c, w, Some(npc)))
        })
        .map(|r| r.start.clone())
}

/// What the dialogue box shows.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    /// NPC id or `player`.
    pub speaker: String,
    pub text: String,
    /// Choice texts with their index in the line's `choices`.
    pub choices: Vec<(usize, String)>,
}

/// A dialogue in progress.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub id: String,
    pub npc: String,
    pub line: usize,
    /// Lines shown so far (guards against loops in data).
    pub shown: u32,
    pub ended: bool,
}

/// Result of moving on.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Moved {
    /// Effects to apply (the picked choice's, then the new line's).
    pub effects: Vec<Effect>,
    /// The dialogue is over.
    pub ended: bool,
}

const MAX_LINES: u32 = 200;

impl Run {
    /// Starts dialogue `id`; returns the run and the first line's effects.
    pub fn start(cat: &QuestCatalog, id: &str) -> Option<(Self, Vec<Effect>)> {
        let d = cat.dialogue(id)?;
        let run = Run {
            id: id.to_owned(),
            npc: d.npc.clone(),
            line: 0,
            shown: 1,
            ended: false,
        };
        Some((run, d.lines[0].effects.clone()))
    }

    pub fn view(&self, cat: &QuestCatalog, save: &QuestSave, w: &dyn QuestWorld) -> Option<View> {
        let d = cat.dialogue(&self.id)?;
        let l = d.lines.get(self.line)?;
        let text = l
            .alt
            .iter()
            .find(|a| save.check_for(cat, &a.when, w, Some(&self.npc)))
            .map_or(&l.say, |a| &a.say);
        let choices = l
            .choices
            .iter()
            .enumerate()
            .filter(|(_, c)| {
                c.when
                    .as_ref()
                    .is_none_or(|c| save.check_for(cat, c, w, Some(&self.npc)))
            })
            .map(|(i, c)| (i, c.say.clone()))
            .collect();
        Some(View {
            speaker: cat.speaker(d, l).to_owned(),
            text: text.clone(),
            choices,
        })
    }

    /// Moves past a line without choices (or with none available).
    pub fn advance(&mut self, cat: &QuestCatalog) -> Moved {
        let Some(d) = cat.dialogue(&self.id) else {
            self.ended = true;
            return Moved {
                ended: true,
                ..Default::default()
            };
        };
        let l = &d.lines[self.line];
        let target = if l.end {
            None
        } else {
            match l.goto.as_deref() {
                Some("end") => None,
                Some(t) => d.index_of(t),
                None => (self.line + 1 < d.lines.len()).then_some(self.line + 1),
            }
        };
        self.go(cat, target, Vec::new())
    }

    /// Picks choice `i` (an index into the line's `choices`).
    pub fn choose(&mut self, cat: &QuestCatalog, i: usize) -> Moved {
        let Some(c) = cat
            .dialogue(&self.id)
            .and_then(|d| d.lines.get(self.line))
            .and_then(|l| l.choices.get(i))
        else {
            return self.advance(cat);
        };
        let d = cat.dialogue(&self.id).expect("checked");
        let target = match c.goto.as_deref() {
            None | Some("end") => None,
            Some(t) => d.index_of(t),
        };
        self.go(cat, target, c.effects.clone())
    }

    /// Whether picking choice `i` opens `screen` when the dialogue ends.
    pub fn opens(&self, cat: &QuestCatalog, i: usize, screen: OpenScreen) -> bool {
        cat.dialogue(&self.id)
            .and_then(|d| d.lines.get(self.line)?.choices.get(i))
            .is_some_and(|c| c.effects.contains(&Effect::Open(screen)))
    }

    /// Whether picking choice `i` starts quest `quest`, at once or through the choices it leads to.
    pub fn offers(&self, cat: &QuestCatalog, i: usize, quest: &str) -> bool {
        let Some(d) = cat.dialogue(&self.id) else {
            return false;
        };
        let starts = |e: &[Effect]| e.iter().any(|e| *e == Effect::Start(quest.to_owned()));
        let Some(first) = d.lines.get(self.line).and_then(|l| l.choices.get(i)) else {
            return false;
        };
        let (mut todo, mut seen) = (vec![first], Vec::new());
        while let Some(c) = todo.pop() {
            if starts(&c.effects) {
                return true;
            }
            let Some(at) = c.goto.as_deref().and_then(|t| d.index_of(t)) else {
                continue;
            };
            // (An offer may take several lines before it is one.)
            let mut at = Some(at);
            while let Some(l) = at.filter(|l| *l < d.lines.len() && !seen.contains(l)) {
                seen.push(l);
                let line = &d.lines[l];
                if starts(&line.effects) {
                    return true;
                }
                todo.extend(&line.choices);
                let next = line.goto.as_deref().map_or(Some(l + 1), |t| d.index_of(t));
                at = next.filter(|_| line.choices.is_empty() && !line.end);
            }
        }
        false
    }

    fn go(&mut self, cat: &QuestCatalog, target: Option<usize>, mut effects: Vec<Effect>) -> Moved {
        self.shown += 1;
        match target {
            Some(t) if self.shown < MAX_LINES => {
                self.line = t;
                if let Some(l) = cat.dialogue(&self.id).and_then(|d| d.lines.get(t)) {
                    effects.extend(l.effects.iter().cloned());
                }
                Moved {
                    effects,
                    ended: false,
                }
            }
            _ => {
                self.ended = true;
                Moved {
                    effects,
                    ended: true,
                }
            }
        }
    }
}

/// Whether the screen these effects of a choice open comes before the rest of the talk, which waits
/// until it is closed: who says "show me" wants to see it, not to hear about tonics first.
pub fn shown_first(moved: &Moved) -> bool {
    !moved.ended && moved.effects.contains(&Effect::Open(OpenScreen::Rack))
}

/// True if `c` mentions only things the quest engine knows (used by the data lint).
pub fn cond_refs<'a>(c: &'a Cond, out: &mut Vec<(&'static str, &'a str)>) {
    match c {
        Cond::All(v) | Cond::Any(v) => v.iter().for_each(|c| cond_refs(c, out)),
        Cond::Not(c) => cond_refs(c, out),
        Cond::Active(q) | Cond::Done(q) | Cond::New(q) | Cond::Ready(q) | Cond::Failed(q) => {
            out.push(("quest", q))
        }
        Cond::Step(q, _) => out.push(("quest", q)),
        Cond::Skill { id, .. } => out.push(("skill", id)),
        Cond::Boss(b) => out.push(("enemy", b)),
        Cond::Met(n) | Cond::Since { npc: n, .. } => out.push(("npc", n)),
        Cond::Flag(f) => out.push(("flag", f)),
        Cond::Item { .. }
        | Cond::Coins(_)
        | Cond::Onboarding
        | Cond::GiftWaiting
        | Cond::Always => {}
    }
}
