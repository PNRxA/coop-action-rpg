//! The saved quest state of a character and the rules that move it: events advance counted
//! objectives, a periodic check evaluates state objectives (be somewhere, hold items, reach a
//! skill level), steps complete when every required objective is met, and the last step
//! finishes the quest. Everything here is engine-free; the game supplies a [`QuestWorld`]
//! (the character, the zone, the clock) and applies the returned [`Note`]s (rewards, sounds,
//! toasts).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::data::{
    Action, Cond, DiscoverWhat, Effect, NpcDef, ObjKind, Objective, QuestCatalog, QuestDef,
    QuestKind,
};

/// Progress of one active quest.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct QuestProgress {
    /// Current step (0-based).
    pub step: usize,
    /// Count per objective of the current step.
    pub counts: Vec<u32>,
    /// Race objectives: seconds left (not saved: a reload re-arms the race).
    #[serde(skip)]
    pub race_left: Option<f32>,
    /// A race ran out (talk to the giver to retry).
    pub failed: bool,
}

/// Everything quest-related a character keeps (save field `quests`; older saves load with
/// the default and are bootstrapped once, see [`QuestSave::bootstrap`]).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct QuestSave {
    /// False until the first session bootstrapped the quests for this character.
    pub started: bool,
    pub active: BTreeMap<String, QuestProgress>,
    pub done: BTreeSet<String>,
    /// Story beats, rescues and dialogue choices.
    pub flags: BTreeSet<String>,
    /// Quest shown in the HUD tracker.
    pub tracked: Option<String>,
    /// Last talk per NPC (unix seconds).
    pub talked: BTreeMap<String, u64>,
    /// The training weapon taken off Wick's rack (`logic/gift.rs`). Added with a default: older
    /// saves load with none and can still take one.
    pub training_weapon: Option<u16>,
}

/// What the quest engine needs from the game.
pub trait QuestWorld {
    fn skill_level(&self, id: &str) -> u16;
    fn item_count(&self, item: u16) -> u32;
    /// Removes `n` of `item` from the bag; false (and nothing removed) if short.
    fn take_items(&mut self, item: u16, n: u32) -> bool;
    fn boss_defeated(&self, kind: &str) -> bool;
    fn coins(&self) -> u32;
    /// Current zone id.
    fn zone(&self) -> &str;
    /// Player feet in tiles.
    fn tile_pos(&self) -> (f32, f32);
    /// Other players in this zone.
    fn allies_here(&self) -> usize;
    /// Unix seconds.
    fn now(&self) -> u64;
    /// Zones discovered / waypoints lit by this character: with `id`, 1 if that one is; else
    /// how many. Secrets and levers are counted from events instead.
    fn discovered(&self, what: DiscoverWhat, id: Option<&str>) -> u32;
}

/// Something that happened in play that objectives may count.
#[derive(Debug, Clone, PartialEq)]
pub enum QuestEvent {
    Kill {
        kind: String,
        elite: bool,
        boss: bool,
    },
    Discover {
        what: DiscoverWhat,
        zone: String,
    },
    Craft,
    Upgrade,
    Salvage,
    Buy,
    Sell,
    BuyNode {
        skill: String,
    },
    Ability {
        id: String,
    },
    Revive,
    /// An emote; `near` lists what the player stood next to (`waypoint`, `shrine`, NPC ids).
    Emote {
        name: String,
        near: Vec<String>,
    },
    /// A dialogue with `npc` ran to its end.
    Talk {
        npc: String,
        dialogue: String,
    },
    Chest,
    Break,
    Action(Action),
    /// Items gathered from a node (`skill` = the gathering skill).
    Gather {
        skill: String,
        item: u16,
        count: u32,
    },
    Catch {
        item: u16,
    },
    /// Made `count` at a station.
    Produce {
        skill: String,
        recipe: String,
        count: u32,
    },
    /// Cooked a camp-fire feast; `allies` ate it too.
    Feast {
        allies: usize,
    },
    /// A co-op combo (Kindred Strike: hit an enemy carrying an ally's status).
    Combo,
    /// Finished a face-to-face trade.
    Trade,
    /// Took part in a world event until its end (`done`: its goal was reached; `allies`:
    /// other players took part).
    WorldEvent {
        kind: String,
        allies: bool,
        done: bool,
    },
    /// Played an instrument; `near` as for an emote.
    Music {
        what: super::data::MusicDeed,
        tune: String,
        near: Vec<String>,
        count: u32,
    },
    /// Beat a mini-boss (`first`: this character's first win over it), with a `Kill` of its own.
    MiniBeaten {
        key: String,
        first: bool,
    },
    /// Caught a rare foe.
    RareFound {
        kind: String,
    },
}

/// What changed, for the game to show / apply.
#[derive(Debug, Clone, PartialEq)]
pub enum Note {
    Started(String),
    /// An objective advanced (`quest`, step, objective index, now, of).
    Progress {
        quest: String,
        step: usize,
        obj: usize,
        now: u32,
        of: u32,
    },
    /// A step finished; the quest moves on to `step` (its effects must be applied).
    StepDone {
        quest: String,
        step: usize,
    },
    /// The quest is finished: apply its rewards (and `next` was started if it has one).
    Completed(String),
    /// A race ran out of time.
    RaceFailed(String),
    /// Items handed over for a deliver objective.
    Delivered {
        item: u16,
        n: u32,
        npc: String,
    },
}

/// Main-chain quests a returning character is placed past, by bosses defeated.
pub const AFTER_COLOSSUS: &str = "what_it_carried";
pub const AFTER_KILNWRAITH: &str = "embers_home";
/// Where a returning character who already beat the Soughmother picks up the story.
pub const AFTER_SOUGHMOTHER: &str = "first_breath";
/// Where a returning character who already beat the Falselight picks up the story.
pub const AFTER_FALSELIGHT: &str = "the_last_crossing";
/// Where a returning character who already beat the Counterpoise picks up the story.
pub const AFTER_COUNTERPOISE: &str = "even_keel";
/// Where a returning character who already beat the Caretaker picks up the story.
pub const AFTER_CARETAKER: &str = "still_in_use";
/// Where an old character without quests starts the story.
pub const VETERAN_START: &str = "the_dimming";
/// The first quest of a new character.
pub const FIRST_QUEST: &str = "first_light";

impl QuestSave {
    pub fn is_active(&self, q: &str) -> bool {
        self.active.contains_key(q)
    }

    pub fn is_done(&self, q: &str) -> bool {
        self.done.contains(q)
    }

    pub fn flag(&self, f: &str) -> bool {
        self.flags.contains(f)
    }

    /// First session of a character: a new one starts the tutorial; an older one (it has XP or
    /// boss kills, i.e. a save from before quests) skips it and joins the main chain at a
    /// sensible point for the bosses it already beat.
    pub fn bootstrap(&mut self, cat: &QuestCatalog, veteran: bool, w: &mut dyn QuestWorld) {
        if self.started {
            return;
        }
        self.started = true;
        if !veteran {
            self.start(cat, FIRST_QUEST, w);
            return;
        }
        let start = if w.boss_defeated("caretaker") {
            AFTER_CARETAKER
        } else if w.boss_defeated("counterpoise") {
            AFTER_COUNTERPOISE
        } else if w.boss_defeated("falselight") {
            AFTER_FALSELIGHT
        } else if w.boss_defeated("soughmother") {
            AFTER_SOUGHMOTHER
        } else if w.boss_defeated("kilnwraith") {
            AFTER_KILNWRAITH
        } else if w.boss_defeated("colossus") {
            AFTER_COLOSSUS
        } else {
            VETERAN_START
        };
        let order = cat.quest(start).map_or(0, |q| q.order);
        let before: Vec<String> = cat
            .main_chain()
            .iter()
            .filter(|q| q.order < order)
            .map(|q| q.id.clone())
            .collect();
        for id in before {
            self.mark_done(cat, &id);
        }
        self.start(cat, start, w);
    }

    /// Content added after a save was made: a finished main quest whose `next` was added later
    /// (act 4 after Embers Home, act 5 after First Breath, act 6 after The Last Crossing, act 7
    /// after Even Keel) starts that quest now. Runs every session; returns the ids started.
    pub fn continue_chains(&mut self, cat: &QuestCatalog, w: &mut dyn QuestWorld) -> Vec<String> {
        if !self.started {
            return Vec::new();
        }
        let mut started = Vec::new();
        for q in cat.main_chain() {
            let Some(next) = &q.next else {
                continue;
            };
            if self.is_done(&q.id) && !self.is_done(next) && !self.is_active(next) {
                self.start(cat, next, w);
                started.push(next.clone());
            }
        }
        started
    }

    /// Finishes a quest without rewards, applying the flags its steps would have set (rescued
    /// NPCs move home, story flags hold). Used for returning players and the tutorial skip.
    pub fn mark_done(&mut self, cat: &QuestCatalog, id: &str) {
        self.active.remove(id);
        if !self.done.insert(id.to_owned()) {
            return;
        }
        if let Some(q) = cat.quest(id) {
            for e in q.steps.iter().flat_map(|s| &s.effects) {
                match e {
                    Effect::Flag(f) => {
                        self.flags.insert(f.clone());
                    }
                    Effect::Unflag(f) => {
                        self.flags.remove(f);
                    }
                    _ => {}
                }
            }
        }
        if self.tracked.as_deref() == Some(id) {
            self.tracked = None;
        }
    }

    /// Starts a quest (if new); state objectives are evaluated at once.
    pub fn start(&mut self, cat: &QuestCatalog, id: &str, w: &mut dyn QuestWorld) -> Vec<Note> {
        let mut notes = Vec::new();
        let Some(q) = cat.quest(id) else {
            return notes;
        };
        if self.is_active(id) || self.is_done(id) {
            return notes;
        }
        self.active
            .insert(id.to_owned(), new_progress(q, 0, &self.flags));
        notes.push(Note::Started(id.to_owned()));
        // Track the newest main quest, or anything if nothing is tracked.
        if self.tracked.is_none() || q.is_main() {
            self.tracked = Some(id.to_owned());
        }
        self.settle(cat, id, w, &mut notes);
        notes
    }

    /// Ends the first-run tutorial: every onboarding quest is finished (no rewards) and the
    /// main chain continues at the first non-tutorial quest.
    pub fn skip_onboarding(&mut self, cat: &QuestCatalog, w: &mut dyn QuestWorld) -> Vec<Note> {
        let tut: Vec<&QuestDef> = cat
            .main_chain()
            .into_iter()
            .filter(|q| q.onboarding)
            .collect();
        let next = tut.last().and_then(|q| q.next.clone());
        for q in &tut {
            self.mark_done(cat, &q.id);
        }
        match next {
            Some(n) => self.start(cat, &n, w),
            None => Vec::new(),
        }
    }

    /// True while a tutorial quest is active.
    pub fn onboarding(&self, cat: &QuestCatalog) -> bool {
        self.active
            .keys()
            .any(|q| cat.quest(q).is_some_and(|d| d.onboarding))
    }

    /// Restarts the current step of `id` (re-arms a failed race).
    pub fn retry(&mut self, cat: &QuestCatalog, id: &str) {
        if let (Some(p), Some(q)) = (self.active.get_mut(id), cat.quest(id)) {
            *p = new_progress(q, p.step, &self.flags);
        }
    }

    /// Counts an event for every active quest.
    pub fn on_event(
        &mut self,
        cat: &QuestCatalog,
        ev: &QuestEvent,
        w: &mut dyn QuestWorld,
    ) -> Vec<Note> {
        let mut notes = Vec::new();
        self.note_early(cat, ev, w);
        let mut ids: Vec<String> = self.active.keys().cloned().collect();
        if let QuestEvent::Talk { npc, dialogue } = ev {
            ids.retain(|id| !self.has_its_own_talk(cat, id, npc, dialogue, w));
        }
        for id in ids {
            let Some(q) = cat.quest(&id) else { continue };
            let Some(p) = self.active.get(&id) else {
                continue;
            };
            let Some(step) = q.steps.get(p.step) else {
                continue;
            };
            let mut changed = false;
            // Talks and hand-ins only count once the rest of the step is done (a turn-in).
            let ready = self.ready(cat, &id);
            for (i, o) in step.objectives.iter().enumerate() {
                let have = self.active[&id].counts.get(i).copied().unwrap_or(0);
                if have >= o.count || o.is_state() || (o.is_talk() && !ready) {
                    continue;
                }
                let add = match_event(o, ev, w);
                // Deliveries take the items when you talk to the NPC.
                let add =
                    if let (ObjKind::Deliver { item, npc }, QuestEvent::Talk { npc: who, .. }) =
                        (&o.kind, ev)
                    {
                        let need = o.count - have;
                        if npc == who && w.take_items(*item, need) {
                            notes.push(Note::Delivered {
                                item: *item,
                                n: need,
                                npc: npc.clone(),
                            });
                            need
                        } else {
                            0
                        }
                    } else {
                        add
                    };
                if add > 0 {
                    let p = self.active.get_mut(&id).expect("active");
                    let c = &mut p.counts[i];
                    *c = (*c + add).min(o.count);
                    let step = p.step;
                    notes.push(Note::Progress {
                        quest: id.clone(),
                        step,
                        obj: i,
                        now: *c,
                        of: o.count,
                    });
                    changed = true;
                }
            }
            if changed {
                self.settle(cat, &id, w, &mut notes);
            }
        }
        notes
    }

    /// `npc` has something else than `dialogue` to say now that quest `id` is done: it waits for the next talk
    /// (two quests handed in with one would lose what is said at the second).
    fn has_its_own_talk(
        &self,
        cat: &QuestCatalog,
        id: &str,
        npc: &str,
        dialogue: &str,
        w: &dyn QuestWorld,
    ) -> bool {
        let Some(def) = cat.npc(npc) else {
            return false;
        };
        // (Only a talk that is itself about another quest leaves this one for later.)
        let about = |c: &Cond| {
            let theirs = self.active.keys().any(|q| q != id && c.names(q));
            theirs && !c.names(id)
        };
        let mut rules = def
            .dialogue
            .iter()
            .filter_map(|r| Some((r, r.when.as_ref()?)));
        rules.clone().any(|(r, c)| r.start == dialogue && about(c))
            && rules.any(|(r, c)| {
                r.start != dialogue && c.hands_in(id) && self.check_for(cat, c, w, Some(npc))
            })
    }

    /// Remembers what somebody is going to ask for ([`super::data::Early`]).
    fn note_early(&mut self, cat: &QuestCatalog, ev: &QuestEvent, w: &dyn QuestWorld) {
        for (id, q) in &cat.quests {
            let at = self.active.get(id).map(|p| p.step);
            for (n, step) in q.steps.iter().enumerate() {
                for o in &step.objectives {
                    let Some(e) = &o.early else { continue };
                    let on_the_way =
                        self.active.contains_key(&e.quest) || at.is_some_and(|at| at < n);
                    if on_the_way && match_event(o, ev, w) > 0 {
                        self.flags.insert(e.flag.clone());
                    }
                }
            }
        }
    }

    /// Whether another kill like `ev` would still count for an active quest that names its kind
    /// ("any foe" and "any elite" are found elsewhere too).
    pub fn wants_kill(&self, cat: &QuestCatalog, ev: &QuestEvent, w: &dyn QuestWorld) -> bool {
        self.active.iter().any(|(id, p)| {
            cat.quest(id)
                .and_then(|q| q.steps.get(p.step))
                .is_some_and(|step| {
                    step.objectives.iter().enumerate().any(|(i, o)| {
                        p.counts.get(i).copied().unwrap_or(0) < o.count
                            && matches!(o.kind, ObjKind::Kill { kind: Some(_), .. })
                            && !o.is_state()
                            && match_event(o, ev, w) > 0
                    })
                })
        })
    }

    /// Periodic check: state objectives (zone, place, items, skill levels, flags, party) and
    /// race timers (`dt` seconds since the last call).
    pub fn tick(&mut self, cat: &QuestCatalog, dt: f32, w: &mut dyn QuestWorld) -> Vec<Note> {
        let mut notes = Vec::new();
        let ids: Vec<String> = self.active.keys().cloned().collect();
        for id in ids {
            let Some(q) = cat.quest(&id) else { continue };
            let mut changed = false;
            let mut failed = false;
            {
                let flags = self.flags.clone();
                let p = self.active.get_mut(&id).expect("active");
                let Some(step) = q.steps.get(p.step) else {
                    continue;
                };
                if let Some(left) = &mut p.race_left {
                    *left -= dt;
                    if *left <= 0.0 && !p.failed {
                        p.failed = true;
                        p.race_left = None;
                        failed = true;
                    }
                }
                // (A save from when the step asked for more.)
                let all = step.objectives.iter().zip(&p.counts);
                changed |= all.into_iter().all(|(o, c)| o.optional || *c >= o.count);
                for (i, o) in step.objectives.iter().enumerate() {
                    let now = match &o.kind {
                        ObjKind::Race { zone, .. } => {
                            if p.failed || p.counts[i] >= o.count {
                                continue;
                            }
                            u32::from(w.zone() == zone) * o.count
                        }
                        _ if o.is_state() => latch(o, p.counts[i], state_count(o, &flags, w)),
                        _ => continue,
                    };
                    let now = now.min(o.count);
                    // State objectives can go back (items sold, zone left) until the step is
                    // done; the tracker shows the live value.
                    if now != p.counts[i] {
                        p.counts[i] = now;
                        changed = true;
                        notes.push(Note::Progress {
                            quest: id.clone(),
                            step: p.step,
                            obj: i,
                            now,
                            of: o.count,
                        });
                    }
                }
            }
            if failed {
                notes.push(Note::RaceFailed(id.clone()));
            }
            // (A save from before a count was lowered has all it needs without any change.)
            let met = self.active.get(&id).is_some_and(|p| {
                q.steps.get(p.step).is_some_and(|st| {
                    !p.failed
                        && st
                            .objectives
                            .iter()
                            .zip(&p.counts)
                            .all(|(o, n)| o.optional || *n >= o.count)
                })
            });
            if changed || met {
                self.settle(cat, &id, w, &mut notes);
            }
        }
        notes
    }

    /// Completes steps whose required objectives are met (several in a row if the next ones
    /// are already satisfied) and the quest after its last step.
    fn settle(
        &mut self,
        cat: &QuestCatalog,
        id: &str,
        w: &mut dyn QuestWorld,
        notes: &mut Vec<Note>,
    ) {
        let Some(q) = cat.quest(id) else { return };
        loop {
            let flags = self.flags.clone();
            let Some(p) = self.active.get_mut(id) else {
                return;
            };
            let Some(step) = q.steps.get(p.step) else {
                return;
            };
            // Fresh step: evaluate state objectives once.
            for (i, o) in step.objectives.iter().enumerate() {
                if o.is_state() {
                    p.counts[i] = latch(o, p.counts[i], state_count(o, &flags, w)).min(o.count);
                }
            }
            let done = step
                .objectives
                .iter()
                .zip(&p.counts)
                .all(|(o, c)| o.optional || *c >= o.count);
            if !done {
                return;
            }
            let finished = p.step;
            let effects = step.effects.clone();
            if finished + 1 < q.steps.len() {
                *p = new_progress(q, finished + 1, &self.flags);
                notes.push(Note::StepDone {
                    quest: id.to_owned(),
                    step: finished,
                });
                self.apply_flags(&effects);
                continue;
            }
            // Last step.
            notes.push(Note::StepDone {
                quest: id.to_owned(),
                step: finished,
            });
            self.apply_flags(&effects);
            self.active.remove(id);
            self.done.insert(id.to_owned());
            notes.push(Note::Completed(id.to_owned()));
            if self.tracked.as_deref() == Some(id) {
                self.tracked = None;
            }
            if let Some(next) = &q.next {
                notes.extend(self.start(cat, next, w));
            }
            if self.tracked.is_none() {
                self.tracked = self.pick_tracked(cat);
            }
            return;
        }
    }

    /// Flag effects of a step happen inside the engine (so conditions see them at once); the
    /// rest go to the game through `StepDone`.
    fn apply_flags(&mut self, effects: &[Effect]) {
        for e in effects {
            match e {
                Effect::Flag(f) => {
                    self.flags.insert(f.clone());
                }
                Effect::Unflag(f) => {
                    self.flags.remove(f);
                }
                _ => {}
            }
        }
    }

    /// The quest the tracker falls back to: the main quest, else the first active side quest.
    pub fn pick_tracked(&self, cat: &QuestCatalog) -> Option<String> {
        let mut v: Vec<(&QuestDef, &String)> = self
            .active
            .keys()
            .filter_map(|id| cat.quest(id).map(|q| (q, id)))
            .collect();
        v.sort_by_key(|(q, _)| (q.kind, q.order));
        v.first().map(|(_, id)| (*id).clone())
    }

    /// The quest in the tracker.
    pub fn followed(&self, cat: &QuestCatalog) -> Option<String> {
        self.tracked
            .clone()
            .filter(|id| self.active.contains_key(id))
            .or_else(|| self.pick_tracked(cat))
    }

    /// Records a talk with `npc` (for `since` / `met` conditions); true the first time.
    pub fn record_talk(&mut self, npc: &str, now: u64) -> bool {
        self.talked.insert(npc.to_owned(), now).is_none()
    }

    /// Drops quests that no longer exist (data changed) and fixes count vectors.
    pub fn sanitize(&mut self, cat: &QuestCatalog) {
        self.active.retain(|id, _| cat.quest(id).is_some());
        for (id, p) in &mut self.active {
            let q = cat.quest(id).expect("kept");
            if p.step >= q.steps.len() {
                p.step = q.steps.len() - 1;
            }
            p.counts.resize(q.steps[p.step].objectives.len(), 0);
            if p.race_left.is_none() && !p.failed {
                p.race_left = race_secs(q, p.step);
            }
        }
        if self
            .tracked
            .as_ref()
            .is_some_and(|t| !self.active.contains_key(t))
        {
            self.tracked = self.pick_tracked(cat);
        }
    }

    // -- conditions ------------------------------------------------------------------------

    pub fn check(&self, cat: &QuestCatalog, c: &Cond, w: &dyn QuestWorld) -> bool {
        self.check_for(cat, c, w, None)
    }

    /// [`Self::check`] while talking to `npc`: `ready` then also needs an open talk / hand-in
    /// for that NPC (and the items for a hand-in).
    pub fn check_for(
        &self,
        cat: &QuestCatalog,
        c: &Cond,
        w: &dyn QuestWorld,
        npc: Option<&str>,
    ) -> bool {
        match c {
            Cond::All(v) => v.iter().all(|c| self.check_for(cat, c, w, npc)),
            Cond::Any(v) => v.iter().any(|c| self.check_for(cat, c, w, npc)),
            Cond::Not(c) => !self.check_for(cat, c, w, npc),
            Cond::Flag(f) => self.flags.contains(f),
            Cond::Active(q) => self.is_active(q),
            Cond::Done(q) => self.is_done(q),
            Cond::New(q) => !self.is_active(q) && !self.is_done(q),
            Cond::Step(q, s) => self.active.get(q).is_some_and(|p| p.step == *s),
            Cond::Ready(q) => match npc {
                Some(n) => self.turn_in(cat, q, n, w),
                None => self.ready(cat, q),
            },
            Cond::Failed(q) => self.active.get(q).is_some_and(|p| p.failed),
            Cond::Skill { id, level } => w.skill_level(id) >= *level,
            Cond::Item { item, n } => w.item_count(*item) >= *n,
            Cond::Boss(b) => w.boss_defeated(b),
            Cond::Coins(n) => w.coins() >= *n,
            Cond::Met(n) => self.talked.contains_key(n),
            Cond::Since { npc, secs } => self
                .talked
                .get(npc)
                .is_none_or(|t| w.now().saturating_sub(*t) >= *secs),
            Cond::Onboarding => self.onboarding(cat),
            Cond::GiftWaiting => crate::logic::gift::waiting(self),
            Cond::Always => true,
        }
    }

    /// Talking to `npc` now would finish a talk / hand-in of quest `id`'s current step.
    pub fn turn_in(&self, cat: &QuestCatalog, id: &str, npc: &str, w: &dyn QuestWorld) -> bool {
        if !self.ready(cat, id) {
            return false;
        }
        let (Some(p), Some(q)) = (self.active.get(id), cat.quest(id)) else {
            return false;
        };
        let Some(step) = q.steps.get(p.step) else {
            return false;
        };
        let mut any = false;
        for (o, c) in step.objectives.iter().zip(&p.counts) {
            if *c >= o.count || o.npc() != Some(npc) {
                continue;
            }
            match &o.kind {
                ObjKind::Deliver { item, .. } if w.item_count(*item) < o.count - c => return false,
                _ => any = true,
            }
        }
        any
    }

    /// Every required objective of the current step is met except talks / deliveries.
    pub fn ready(&self, cat: &QuestCatalog, id: &str) -> bool {
        let (Some(p), Some(q)) = (self.active.get(id), cat.quest(id)) else {
            return false;
        };
        let Some(step) = q.steps.get(p.step) else {
            return false;
        };
        step.objectives
            .iter()
            .zip(&p.counts)
            .all(|(o, c)| o.optional || o.is_talk() || *c >= o.count)
    }

    /// NPCs the active quests currently want the player to talk to (quest markers), with
    /// whether the talk would finish something (`true` = turn-in, `false` = just a talk).
    pub fn wanted_npcs(&self, cat: &QuestCatalog) -> BTreeMap<String, bool> {
        let mut out = BTreeMap::new();
        for (id, p) in &self.active {
            let Some(step) = cat.quest(id).and_then(|q| q.steps.get(p.step)) else {
                continue;
            };
            let ready = self.ready(cat, id);
            for (o, c) in step.objectives.iter().zip(&p.counts) {
                if let Some(n) = o.npc()
                    && *c < o.count
                {
                    let e = out.entry(n.to_owned()).or_insert(false);
                    *e |= ready;
                }
            }
        }
        out
    }

    /// What `npc` may say in passing now: what belongs to this part of the story, and what always fits.
    pub fn barks<'a>(
        &self,
        cat: &QuestCatalog,
        npc: &'a NpcDef,
        w: &dyn QuestWorld,
    ) -> Vec<&'a str> {
        npc.barks
            .iter()
            .filter(|b| b.when.as_ref().is_none_or(|c| self.check(cat, c, w)))
            .map(|b| b.say.as_str())
            .collect()
    }

    /// Side quests an NPC could give right now (not started, `available` holds).
    pub fn offers(&self, cat: &QuestCatalog, npc: &str, w: &dyn QuestWorld) -> Vec<String> {
        cat.quests
            .values()
            .filter(|q| q.giver == npc && q.kind == QuestKind::Side)
            .filter(|q| !self.is_active(&q.id) && !self.is_done(&q.id))
            .filter(|q| q.available.as_ref().is_some_and(|c| self.check(cat, c, w)))
            .map(|q| q.id.clone())
            .collect()
    }

    /// Where the open objectives of quest `id`'s step are: the ones to do now, not the talk that
    /// ends the step while something else is left. (A companion shows the way.)
    pub fn goal_places(&self, cat: &QuestCatalog, id: &str) -> Vec<GoalPlace> {
        let (Some(q), Some(p)) = (cat.quest(id), self.active.get(id)) else {
            return Vec::new();
        };
        let Some(step) = q.steps.get(p.step) else {
            return Vec::new();
        };
        let open: Vec<&Objective> = step
            .objectives
            .iter()
            .zip(&p.counts)
            .filter(|(o, c)| **c < o.count && !o.optional)
            .map(|(o, _)| o)
            .collect();
        let busy = open.iter().any(|o| o.npc().is_none());
        open.into_iter()
            .filter(|o| !busy || o.npc().is_none())
            .filter_map(|o| {
                let at = match o.kind {
                    ObjKind::Reach { x, y, .. } => Some(crate::logic::zone::cell_feet(x, y)),
                    _ => None,
                };
                let homes: Vec<String> = o.zone().map(str::to_owned).into_iter().collect();
                let npc = o.npc().map(str::to_owned);
                (npc.is_some() || !homes.is_empty()).then_some(GoalPlace { npc, homes, at })
            })
            .collect()
    }
}

/// One place an objective sends the player to ([`QuestSave::goal_places`]).
#[derive(Debug, Clone, PartialEq)]
pub struct GoalPlace {
    /// Someone to talk to (their zones are filled in by whoever knows the world).
    pub npc: Option<String>,
    /// Zones it is in.
    pub homes: Vec<String>,
    /// The very spot, if the objective names one (world px).
    pub at: Option<super::super::math::V2>,
}

fn race_secs(q: &QuestDef, step: usize) -> Option<f32> {
    q.steps
        .get(step)?
        .objectives
        .iter()
        .find_map(|o| match o.kind {
            ObjKind::Race { secs, .. } => Some(secs),
            _ => None,
        })
}

fn new_progress(q: &QuestDef, step: usize, flags: &BTreeSet<String>) -> QuestProgress {
    let done = |o: &Objective| match &o.early {
        Some(e) if flags.contains(&e.flag) => o.count,
        _ => 0,
    };
    let objectives = q.steps.get(step).map_or(&[][..], |s| &s.objectives);
    QuestProgress {
        step,
        counts: objectives.iter().map(done).collect(),
        race_left: race_secs(q, step),
        failed: false,
    }
}

/// State objectives hold once reached within the step (entering two zones in turn, a flag),
/// except items in the bag, which can be sold or dropped again.
fn latch(o: &Objective, prev: u32, now: u32) -> u32 {
    match o.kind {
        ObjKind::Collect { .. } => now,
        _ => now.max(prev),
    }
}

/// Current value of a state objective.
fn state_count(o: &Objective, flags: &BTreeSet<String>, w: &dyn QuestWorld) -> u32 {
    match &o.kind {
        ObjKind::Enter { zone } => u32::from(w.zone() == zone) * o.count,
        ObjKind::Reach { zone, x, y, r } => {
            let (px, py) = w.tile_pos();
            let near = w.zone() == zone
                && (px - (*x as f32 + 0.5)).abs() <= *r
                && (py - (*y as f32 + 1.0)).abs() <= *r;
            u32::from(near) * o.count
        }
        ObjKind::Collect { item } => w.item_count(*item),
        ObjKind::SkillLevel { skill, level } => u32::from(w.skill_level(skill) >= *level) * o.count,
        ObjKind::Flag { flag } => u32::from(flags.contains(flag)) * o.count,
        ObjKind::Party => u32::from(w.allies_here() > 0) * o.count,
        ObjKind::Discover { what, id } => w.discovered(*what, id.as_deref()),
        ObjKind::Kill {
            kind: Some(k),
            boss: true,
            ..
        } => u32::from(w.boss_defeated(k)) * o.count,
        _ => 0,
    }
}

/// How much an event adds to a counted objective (deliveries are handled by the caller).
fn match_event(o: &Objective, ev: &QuestEvent, w: &dyn QuestWorld) -> u32 {
    let hit = match (&o.kind, ev) {
        (
            ObjKind::Kill {
                kind,
                elite,
                boss,
                zone,
                with_ally,
            },
            QuestEvent::Kill {
                kind: k,
                elite: e,
                boss: b,
            },
        ) => {
            kind.as_ref().is_none_or(|x| x == k)
                && (!*elite || *e)
                && (!*boss || *b)
                && zone.as_ref().is_none_or(|z| z == w.zone())
                && (!*with_ally || w.allies_here() > 0)
        }
        (ObjKind::Discover { what, id }, QuestEvent::Discover { what: w2, zone }) => {
            what == w2 && id.as_ref().is_none_or(|z| z == zone)
        }
        (ObjKind::Craft, QuestEvent::Craft)
        | (ObjKind::Upgrade, QuestEvent::Upgrade)
        | (ObjKind::Salvage, QuestEvent::Salvage)
        | (ObjKind::Buy, QuestEvent::Buy)
        | (ObjKind::Sell, QuestEvent::Sell)
        | (ObjKind::Revive, QuestEvent::Revive)
        | (ObjKind::Chest { zone: None }, QuestEvent::Chest)
        | (ObjKind::Break, QuestEvent::Break) => true,
        (ObjKind::Chest { zone: Some(z) }, QuestEvent::Chest) => z == w.zone(),
        (ObjKind::BuyNode { skill }, QuestEvent::BuyNode { skill: s }) => {
            skill.as_ref().is_none_or(|x| x == s)
        }
        (ObjKind::Ability { ability }, QuestEvent::Ability { id }) => {
            ability.as_ref().is_none_or(|a| a == id)
                // "Any ability" doesn't count Hearthmend or weapon specials.
                && (ability.is_some() || (id != "mend" && id != "special"))
        }
        (ObjKind::Emote { emote, zone, near }, QuestEvent::Emote { name, near: n }) => {
            emote.as_ref().is_none_or(|e| e == name)
                && zone.as_ref().is_none_or(|z| z == w.zone())
                && near.as_ref().is_none_or(|x| n.contains(x))
        }
        (
            ObjKind::Talk { npc, dialogue },
            QuestEvent::Talk {
                npc: n,
                dialogue: d,
            },
        ) => npc == n && dialogue.as_ref().is_none_or(|x| x == d),
        (ObjKind::Action { action }, QuestEvent::Action(a)) => action == a,
        (
            ObjKind::Gather { skill, item },
            QuestEvent::Gather {
                skill: s,
                item: i,
                count,
            },
        ) => {
            let ok = skill.as_ref().is_none_or(|x| x == s) && item.is_none_or(|x| x == *i);
            return if ok { *count } else { 0 };
        }
        (ObjKind::Catch { item }, QuestEvent::Catch { item: i }) => item.is_none_or(|x| x == *i),
        (
            ObjKind::Produce { skill, recipe },
            QuestEvent::Produce {
                skill: s,
                recipe: r,
                count,
            },
        ) => {
            let ok =
                skill.as_ref().is_none_or(|x| x == s) && recipe.as_ref().is_none_or(|x| x == r);
            return if ok { *count } else { 0 };
        }
        (ObjKind::Feast { with_ally }, QuestEvent::Feast { allies }) => !*with_ally || *allies > 0,
        (ObjKind::Combo, QuestEvent::Combo) | (ObjKind::Trade, QuestEvent::Trade) => true,
        (
            ObjKind::WorldEvent { kind, with_ally },
            QuestEvent::WorldEvent {
                kind: k,
                allies,
                done,
            },
        ) => *done && kind.as_ref().is_none_or(|x| x == k) && (!*with_ally || *allies),
        (
            ObjKind::Music { what, tune, near },
            QuestEvent::Music {
                what: w2,
                tune: t,
                near: n,
                count,
            },
        ) => {
            let ok = what == w2
                && tune.as_ref().is_none_or(|x| x == t)
                && near.as_ref().is_none_or(|x| n.contains(x));
            return if ok { *count } else { 0 };
        }
        _ => false,
    };
    u32::from(hit)
}
