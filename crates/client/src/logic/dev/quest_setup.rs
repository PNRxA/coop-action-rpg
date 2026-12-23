//! Putting a quest into any state with the rest of the story to match: what comes before it is
//! finished, what the main story has after it isn't started, and the flags (which decide who
//! stands where) are the ones play would have set.

use std::collections::BTreeSet;

use crate::logic::quests::QuestSave;
use crate::logic::quests::data::{Cond, Effect, ObjKind, QuestCatalog, QuestDef, Step};
use crate::logic::quests::state::QuestProgress;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want {
    None,
    /// Active at this step (0-based).
    Active(usize),
    Done,
}

/// What the caller still has to do.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Change {
    /// The quest that follows the finished one: start it the normal way.
    pub start: Option<String>,
    /// Bosses the finished steps were about: mark them defeated.
    pub bosses: BTreeSet<String>,
    /// Conditions of the quest that a story set-up can't meet (a skill level...).
    pub unmet: Vec<String>,
}

/// Flags a step leaves behind (its effects, and the ones it waited for).
fn flags_of(s: &Step) -> impl Iterator<Item = &String> {
    let effects = s.effects.iter().filter_map(|e| match e {
        Effect::Flag(f) => Some(f),
        _ => None,
    });
    let goals = s.objectives.iter().filter_map(|o| match &o.kind {
        ObjKind::Flag { flag } => Some(flag),
        _ => None,
    });
    effects.chain(goals)
}

/// `step` counts as played.
fn pass(q: &mut QuestSave, step: &Step, ch: &mut Change) {
    for f in flags_of(step) {
        q.flags.insert(f.clone());
    }
    for e in &step.effects {
        if let Effect::Unflag(f) = e {
            q.flags.remove(f);
        }
    }
    for o in &step.objectives {
        if let ObjKind::Kill {
            kind: Some(k),
            boss: true,
            ..
        } = &o.kind
        {
            ch.bosses.insert(k.clone());
        }
    }
}

fn finish(q: &mut QuestSave, cat: &QuestCatalog, def: &QuestDef, ch: &mut Change) {
    if q.is_done(&def.id) {
        return;
    }
    q.mark_done(cat, &def.id);
    for s in &def.steps {
        pass(q, s, ch);
    }
}

/// Neither started nor finished; the flags of its steps go too, unless another finished quest
/// (or a finished step of an active one) set them.
fn forget(q: &mut QuestSave, cat: &QuestCatalog, id: &str) {
    let was = q.active.remove(id).is_some() | q.done.remove(id);
    let Some(def) = cat.quest(id).filter(|_| was) else {
        return;
    };
    // (Wick's training weapon comes with it: it can be taken once more.)
    if id == crate::logic::quests::state::FIRST_QUEST {
        q.training_weapon = None;
    }
    let mut held: BTreeSet<&String> = BTreeSet::new();
    for d in cat.quests.values() {
        let passed = if q.is_done(&d.id) {
            d.steps.len()
        } else {
            q.active.get(&d.id).map_or(0, |p| p.step)
        };
        held.extend(d.steps.iter().take(passed).flat_map(flags_of));
    }
    for f in def.steps.iter().flat_map(flags_of) {
        if !held.contains(f) {
            q.flags.remove(f);
        }
    }
}

/// Finishes everything the main story has before `def`.
fn finish_before(q: &mut QuestSave, cat: &QuestCatalog, def: &QuestDef, ch: &mut Change) {
    for m in cat.main_chain() {
        if m.order < def.order && m.id != def.id {
            finish(q, cat, m, ch);
        }
    }
}

/// Makes a side quest's `available` condition hold where the story can.
fn allow(q: &mut QuestSave, cat: &QuestCatalog, c: &Cond, ch: &mut Change) {
    match c {
        Cond::All(v) => v.iter().for_each(|c| allow(q, cat, c, ch)),
        Cond::Any(v) => {
            if let Some(c) = v.first() {
                allow(q, cat, c, ch);
            }
        }
        Cond::Flag(f) => {
            q.flags.insert(f.clone());
        }
        Cond::Boss(b) => {
            ch.bosses.insert(b.clone());
        }
        Cond::Done(id) => {
            if let Some(d) = cat.quest(id)
                && !q.is_done(id)
            {
                if d.is_main() {
                    finish_before(q, cat, d, ch);
                } else if let Some(c) = &d.available {
                    allow(q, cat, c, ch);
                }
                finish(q, cat, d, ch);
                if let Some(n) = &d.next
                    && !q.is_done(n)
                    && !q.is_active(n)
                {
                    ch.start = Some(n.clone());
                }
            }
        }
        Cond::Always => {}
        other => ch.unmet.push(format!("{other:?}")),
    }
}

/// Puts quest `id` into the wanted state.
pub fn set(q: &mut QuestSave, cat: &QuestCatalog, id: &str, want: Want) -> Result<Change, String> {
    let def = cat.quest(id).ok_or("unknown quest")?;
    if let Want::Active(s) = want
        && s >= def.steps.len()
    {
        return Err(format!(
            "{id} has {} step(s), numbered from 1",
            def.steps.len()
        ));
    }
    // (Otherwise the session's first look at the quests would place this character anew.)
    q.started = true;
    let mut ch = Change::default();
    if def.is_main() {
        if want != Want::None {
            finish_before(q, cat, def, &mut ch);
        }
        if want != Want::Done {
            for m in cat.main_chain() {
                if m.order > def.order {
                    forget(q, cat, &m.id);
                }
            }
        }
    } else if want != Want::None
        && let Some(c) = &def.available
    {
        allow(q, cat, c, &mut ch);
    }
    match want {
        Want::None => forget(q, cat, id),
        Want::Done => {
            finish(q, cat, def, &mut ch);
            if let Some(n) = &def.next
                && !q.is_done(n)
                && !q.is_active(n)
            {
                ch.start = Some(n.clone());
            }
        }
        Want::Active(step) => {
            forget(q, cat, id);
            for s in &def.steps[..step] {
                pass(q, s, &mut ch);
            }
            q.active.insert(
                id.to_owned(),
                QuestProgress {
                    step,
                    ..Default::default()
                },
            );
            // Fresh counts for that step (and its race timer).
            q.retry(cat, id);
            q.tracked = Some(id.to_owned());
        }
    }
    if q.tracked.as_ref().is_none_or(|t| !q.is_active(t)) {
        q.tracked = q.pick_tracked(cat);
    }
    Ok(ch)
}

/// `done`, `step 2/5`, `not started`.
pub fn state(q: &QuestSave, def: &QuestDef) -> String {
    match q.active.get(&def.id) {
        Some(p) => format!("step {}/{}", p.step + 1, def.steps.len()),
        None if q.is_done(&def.id) => "done".into(),
        None => "not started".into(),
    }
}

/// Every flag a quest or a dialogue can set.
pub fn known_flags(cat: &QuestCatalog) -> BTreeSet<String> {
    let dialogue = cat.dialogues.values().flat_map(|d| &d.lines).flat_map(|l| {
        l.effects
            .iter()
            .chain(l.choices.iter().flat_map(|c| &c.effects))
    });
    dialogue
        .filter_map(|e| match e {
            Effect::Flag(f) => Some(f.clone()),
            _ => None,
        })
        .chain(
            cat.quests
                .values()
                .flat_map(|q| &q.steps)
                .flat_map(flags_of)
                .cloned(),
        )
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::quests::QuestWorld;
    use crate::logic::quests::data::DiscoverWhat;
    use crate::logic::quests::quests;

    /// Knows nothing: only what the save says counts.
    struct Blank(BTreeSet<String>);

    impl QuestWorld for Blank {
        fn skill_level(&self, _: &str) -> u16 {
            1
        }
        fn item_count(&self, _: u16) -> u32 {
            0
        }
        fn take_items(&mut self, _: u16, _: u32) -> bool {
            false
        }
        fn boss_defeated(&self, kind: &str) -> bool {
            self.0.contains(kind)
        }
        fn coins(&self) -> u32 {
            0
        }
        fn zone(&self) -> &str {
            "nowhere"
        }
        fn tile_pos(&self) -> (f32, f32) {
            (0.0, 0.0)
        }
        fn allies_here(&self) -> usize {
            0
        }
        fn now(&self) -> u64 {
            1000
        }
        fn discovered(&self, _: DiscoverWhat, _: Option<&str>) -> u32 {
            0
        }
    }

    /// The save as the game would accept it: loading changes nothing.
    fn valid(q: &QuestSave, what: &str) {
        let cat = quests();
        let mut again: QuestSave =
            serde_json::from_str(&serde_json::to_string(q).unwrap()).unwrap();
        again.sanitize(cat);
        assert_eq!(&again, q, "{what}");
        assert!(q.active.keys().all(|k| !q.is_done(k)), "{what}");
        assert!(
            q.tracked.as_ref().is_none_or(|t| q.is_active(t)),
            "{what}: tracks {:?}",
            q.tracked
        );
        assert!(q.active.is_empty() || q.tracked.is_some(), "{what}");
    }

    /// Every quest and every step, from a new character and from a finished story.
    #[test]
    fn every_quest_and_step_leaves_a_valid_story() {
        let cat = quests();
        let mut veteran = QuestSave::default();
        for q in cat.quests.values() {
            set(&mut veteran, cat, &q.id, Want::Done).unwrap();
        }
        valid(&veteran, "all done");
        for def in cat.quests.values() {
            let mut wants = vec![Want::None, Want::Done];
            wants.extend((0..def.steps.len()).map(Want::Active));
            for start in [QuestSave::default(), veteran.clone()] {
                for want in &wants {
                    let what = format!("{} {want:?}", def.id);
                    let mut q = start.clone();
                    let ch = set(&mut q, cat, &def.id, *want).unwrap();
                    let mut w = Blank(ch.bosses.clone());
                    if let Some(n) = &ch.start {
                        assert!(!q.start(cat, n, &mut w).is_empty(), "{what}: {n}");
                    }
                    valid(&q, &what);
                    match want {
                        Want::None => assert!(!q.is_active(&def.id) && !q.is_done(&def.id)),
                        Want::Done => assert!(q.is_done(&def.id), "{what}"),
                        Want::Active(s) => assert_eq!(q.active[&def.id].step, *s, "{what}"),
                    }
                    if def.is_main() && *want != Want::None {
                        for m in cat.main_chain() {
                            if m.order < def.order {
                                assert!(q.is_done(&m.id), "{what}: {} comes first", m.id);
                            } else if m.order > def.order && *want != Want::Done {
                                assert!(!q.is_done(&m.id) && !q.is_active(&m.id), "{what}");
                            }
                        }
                    }
                    if *want != Want::None
                        && ch.unmet.is_empty()
                        && let Some(c) = &def.available
                    {
                        assert!(q.check(cat, c, &w), "{what}: still not available");
                    }
                }
            }
            let n = def.steps.len();
            let mut q = QuestSave::default();
            assert!(set(&mut q, cat, &def.id, Want::Active(n)).is_err());
            assert_eq!(q, QuestSave::default(), "a mistake changes nothing");
        }
        assert!(set(&mut QuestSave::default(), cat, "nope", Want::Done).is_err());
    }

    #[test]
    fn flags_follow_the_story_both_ways() {
        let cat = quests();
        let (def, step, flag) = cat
            .quests
            .values()
            .find_map(|q| {
                q.steps.iter().enumerate().find_map(|(i, s)| {
                    let f = flags_of(s).next()?.clone();
                    Some((q, i, f))
                })
            })
            .expect("a quest sets a flag");
        let mut q = QuestSave::default();
        q.flags.insert("chosen_in_a_dialogue".into());
        set(&mut q, cat, &def.id, Want::Done).unwrap();
        assert!(q.flag(&flag));
        set(&mut q, cat, &def.id, Want::Active(step)).unwrap();
        assert!(!q.flag(&flag), "back to the step that sets it");
        assert!(q.flag("chosen_in_a_dialogue"));
        assert!(known_flags(cat).contains(&flag));
        assert_eq!(
            state(&q, def),
            format!("step {}/{}", step + 1, def.steps.len())
        );
    }
}
