//! Data model of NPCs, dialogue and quests (`godot/data/{npcs,dialogue,quests}.json`, loaded
//! from `res://data/` at startup; the build embeds the same files as the fallback) plus the
//! quest XP rates in `skills.json` `quest_xp`.
//!
//! Conditions and effects are small externally tagged JSON objects (`{"flag": "x"}`,
//! `{"start": "quest"}`), shared by dialogue nodes, choices, NPC dialogue rules, NPC
//! visibility and quests. The formats are documented in `docs/QUESTS.md`.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

pub const NPCS_EMBEDDED: &str = include_str!("../../../../../godot/data/npcs.json");
pub const DIALOGUE_EMBEDDED: &str = include_str!("../../../../../godot/data/dialogue.json");
pub const QUESTS_EMBEDDED: &str = include_str!("../../../../../godot/data/quests.json");
pub const NPCS_PATH: &str = "res://data/npcs.json";
pub const DIALOGUE_PATH: &str = "res://data/dialogue.json";
pub const QUESTS_PATH: &str = "res://data/quests.json";

// ---------------------------------------------------------------------------------------------
// Conditions and effects
// ---------------------------------------------------------------------------------------------

/// A condition on the character's state. Externally tagged: `{"flag": "rescued_tamsin"}`,
/// `{"not": {...}}`, `{"skill": {"id": "tending", "level": 5}}`...
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cond {
    /// Every condition holds.
    All(Vec<Cond>),
    /// At least one holds.
    Any(Vec<Cond>),
    Not(Box<Cond>),
    /// A character flag is set (dialogue choices, rescues, story beats).
    Flag(String),
    /// The quest is in the log (started, not finished).
    Active(String),
    /// The quest is finished.
    Done(String),
    /// Neither started nor finished.
    New(String),
    /// The quest is active at exactly this step (0-based).
    Step(String, usize),
    /// The quest is active and its current step's required objectives are all met except
    /// the `talk` objectives (so a turn-in dialogue can be offered).
    Ready(String),
    /// The quest is active and its race timer ran out (offer a retry).
    Failed(String),
    /// A skill is at least this level.
    Skill {
        id: String,
        level: u16,
    },
    /// At least `n` of an item in the bag.
    Item {
        item: u16,
        n: u32,
    },
    /// A boss kind (`enemies.json` key) defeated by this character.
    Boss(String),
    /// At least this many coins carried.
    Coins(u32),
    /// Talked to this NPC before.
    Met(String),
    /// At least `secs` seconds since the last talk with `npc` (true if never talked).
    Since {
        npc: String,
        secs: u64,
    },
    /// The first-run tutorial is still running.
    Onboarding,
    /// Wick's free training weapon hasn't been taken yet (`logic/gift.rs`).
    GiftWaiting,
    /// Constant (handy in data while authoring).
    Always,
}

impl Cond {
    /// A dialogue rule with this condition is where quest `id` is handed in.
    pub fn hands_in(&self, id: &str) -> bool {
        match self {
            Cond::All(l) | Cond::Any(l) => l.iter().any(|c| c.hands_in(id)),
            Cond::Ready(q) => q == id,
            _ => false,
        }
    }

    /// It asks how quest `id` stands.
    pub fn names(&self, id: &str) -> bool {
        match self {
            Cond::All(l) | Cond::Any(l) => l.iter().any(|c| c.names(id)),
            Cond::Ready(q) | Cond::Step(q, _) | Cond::Active(q) | Cond::Failed(q) => q == id,
            _ => false,
        }
    }
}

/// Station screens a dialogue can open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpenScreen {
    Shop,
    Forge,
    Stash,
    Board,
    /// Instruments and sheets for sale (`game/music_book.rs`).
    Instruments,
    /// Wick's rack: one free training weapon (`logic/gift.rs`).
    Rack,
    /// Hob Tallow's yard: a journey with the lamp cart (`game/haul.rs`).
    Haul,
}

/// What a `music` objective asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MusicDeed {
    /// Notes played (counts notes).
    Notes,
    /// A written tune played through well.
    Tune,
    /// Played together with another player.
    Together,
}

/// Something a dialogue node / choice / finished step does. Externally tagged.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// Start a quest (no-op if active or done).
    Start(String),
    /// Restart the current step of a quest (a failed race).
    Retry(String),
    /// Set / clear a character flag.
    Flag(String),
    Unflag(String),
    /// Give / take items (taking checks the bag first; nothing is taken if short).
    Give {
        item: u16,
        n: u16,
    },
    Take {
        item: u16,
        n: u16,
    },
    /// Give coins.
    Coins(u32),
    /// Take coins (if carried).
    Pay(u32),
    /// Open a hub station screen when the dialogue ends.
    Open(OpenScreen),
    /// Light a waypoint for this character.
    Waypoint(String),
    /// Skill XP: `rate` names a base in `skills.json` `quest_xp.rates`, times `mul`.
    Xp {
        skill: String,
        rate: String,
        #[serde(default = "one")]
        mul: f32,
    },
    /// Unlock an account title / dye.
    Title(String),
    Dye(String),
    /// A companion joins the account (catalogue id).
    Companion(String),
    /// End the first-run tutorial (finishes the onboarding quests without their rewards).
    SkipOnboarding,
}

fn one() -> f32 {
    1.0
}

// ---------------------------------------------------------------------------------------------
// NPCs
// ---------------------------------------------------------------------------------------------

/// Which NPC dialogue starts when the player talks to them: the first rule whose `when` holds.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct DialogueRule {
    #[serde(default)]
    pub when: Option<Cond>,
    pub start: String,
}

/// Something said in passing: plain text, or `{"say": ..., "when": ...}` for a while of the story.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(from = "BarkForm")]
pub struct Bark {
    pub say: String,
    pub when: Option<Cond>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum BarkForm {
    Plain(String),
    While { say: String, when: Cond },
}

impl From<BarkForm> for Bark {
    fn from(f: BarkForm) -> Self {
        match f {
            BarkForm::Plain(say) => Self { say, when: None },
            BarkForm::While { say, when } => Self {
                say,
                when: Some(when),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct NpcDef {
    pub id: String,
    pub name: String,
    /// One line under the name (dialogue box, quest log).
    #[serde(default)]
    pub role: String,
    /// Sheet key in `assets/npcs/npcs.json` (idle + talk rows); `""` = drawn by a prop.
    #[serde(default)]
    pub sprite: String,
    /// Portrait key in `assets/npcs/npcs.json` `portraits`.
    #[serde(default)]
    pub portrait: String,
    /// Dialogue blip pitch group: `low`, `mid`, `high`, `chirp`.
    #[serde(default = "mid")]
    pub voice: String,
    /// Name colour in the dialogue box.
    #[serde(default = "name_rgb")]
    pub color: [u8; 3],
    /// The hub station this NPC tends (`shop`, `forge`, `stash`, `board`): using the station
    /// starts this NPC's dialogue, and their sprite beside it is not itself interactive.
    #[serde(default)]
    pub station: Option<OpenScreen>,
    /// Per zone: when the NPC is there (a zone missing from the map: always, if placed).
    #[serde(default)]
    pub appear: BTreeMap<String, Cond>,
    /// Something else they have for the player: the `!` shows while this holds.
    #[serde(default)]
    pub offers: Option<Cond>,
    #[serde(default)]
    pub dialogue: Vec<DialogueRule>,
    /// Short lines said over their head when the player walks by (random, rate limited).
    #[serde(default)]
    pub barks: Vec<Bark>,
    /// Sheet key of furniture drawn beside the NPC in the hub (a rescued NPC's corner).
    #[serde(default)]
    pub stall: Option<String>,
    /// The same, by zone, for those whose corner isn't (only) in the hub.
    #[serde(default)]
    pub stalls: BTreeMap<String, String>,
    /// By zone: what they hide under there. It is drawn in their place.
    #[serde(default)]
    pub under: BTreeMap<String, String>,
}

fn mid() -> String {
    "mid".into()
}

fn name_rgb() -> [u8; 3] {
    [255, 214, 120]
}

// ---------------------------------------------------------------------------------------------
// Dialogue
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Choice {
    pub say: String,
    #[serde(default)]
    pub when: Option<Cond>,
    #[serde(default, rename = "do")]
    pub effects: Vec<Effect>,
    /// Node id to go to; `None` ends the dialogue.
    #[serde(default)]
    pub goto: Option<String>,
}

/// One line of dialogue.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Line {
    #[serde(default)]
    pub id: Option<String>,
    /// Speaker NPC id; `player` for the player; default the dialogue's NPC.
    #[serde(default)]
    pub who: Option<String>,
    pub say: String,
    /// Alternative texts: the first whose `when` holds replaces `say`.
    #[serde(default)]
    pub alt: Vec<AltLine>,
    /// Run when the line is shown.
    #[serde(default, rename = "do")]
    pub effects: Vec<Effect>,
    #[serde(default)]
    pub choices: Vec<Choice>,
    /// Next line by id (default: the following line; `end` = stop here).
    #[serde(default)]
    pub goto: Option<String>,
    /// Last line of a branch.
    #[serde(default)]
    pub end: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct AltLine {
    pub when: Cond,
    pub say: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Dialogue {
    /// The NPC speaking (default speaker; also who a `talk` objective is about).
    pub npc: String,
    pub lines: Vec<Line>,
}

impl Dialogue {
    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.lines.iter().position(|l| l.id.as_deref() == Some(id))
    }
}

// ---------------------------------------------------------------------------------------------
// Quests
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum QuestKind {
    Main,
    Side,
}

/// What "discover" objectives count.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscoverWhat {
    Zone,
    Secret,
    Waypoint,
    Lever,
    /// A wakelamp come alight near the player, whoever woke it (each once a visit).
    Lamp,
}

/// Player actions for the tutorial and challenges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Move,
    Jump,
    Dash,
    Slash,
    Pogo,
    AirJump,
    WallJump,
    /// Hearthmend or a tonic.
    Heal,
    /// Opened the Skills tab.
    SkillsMenu,
    /// Opened the Kit tab.
    KitMenu,
    /// Opened the quest log.
    QuestLog,
    /// Opened the world map.
    Map,
    /// Rested at a shrine or waypoint.
    Rest,
    /// Went into your own lodging.
    EnterLodging,
    /// Placed a furnishing in your lodging.
    PlaceFurnishing,
    /// Had a share of what a treasure chart leads to.
    DigUp,
    /// Built a lamp of one's own on a post (docs/OWN_LAMPS.md).
    LightLamp,
}

/// One objective's kind and parameters (`"type": "kill"` ...).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ObjKind {
    /// Defeat enemies (`kind` = `enemies.json` key; any if absent). Kills by anyone in the zone
    /// count for everyone present.
    Kill {
        #[serde(default)]
        kind: Option<String>,
        #[serde(default)]
        elite: bool,
        #[serde(default)]
        boss: bool,
        #[serde(default)]
        zone: Option<String>,
        /// Only kills while another player is in the zone.
        #[serde(default)]
        with_ally: bool,
    },
    /// Be in a zone.
    Enter {
        zone: String,
    },
    /// Discover zones / secrets / waypoints / levers / lamps (`id` = a zone id to narrow it down).
    Discover {
        what: DiscoverWhat,
        #[serde(default)]
        id: Option<String>,
    },
    /// Stand near a tile of a zone (`r` tiles, default 2).
    Reach {
        zone: String,
        x: i32,
        y: i32,
        #[serde(default = "two")]
        r: f32,
    },
    /// Reach a zone within `secs` of the step starting (or a retry). Fails when time runs out.
    Race {
        zone: String,
        secs: f32,
    },
    /// Hold `count` of an item in the bag.
    Collect {
        item: u16,
    },
    /// Hand `count` of an item to `npc` (taken when you talk to them).
    Deliver {
        item: u16,
        npc: String,
    },
    /// Forge work / trading.
    Craft,
    Upgrade,
    Salvage,
    Buy,
    Sell,
    /// Reach a level in a skill.
    SkillLevel {
        skill: String,
        level: u16,
    },
    /// Learn tree node ranks (in a skill, or any).
    BuyNode {
        #[serde(default)]
        skill: Option<String>,
    },
    /// Use abilities (an id, `mend` for Hearthmend, `special` for charged heavies; any if
    /// absent).
    Ability {
        #[serde(default)]
        ability: Option<String>,
    },
    /// Revive a downed ally.
    Revive,
    /// Play an emote (by name, any if absent) in a zone, optionally near its waypoint or an NPC.
    Emote {
        #[serde(default)]
        emote: Option<String>,
        #[serde(default)]
        zone: Option<String>,
        /// `waypoint`, `shrine` or an NPC id.
        #[serde(default)]
        near: Option<String>,
    },
    /// Talk to an NPC (a specific dialogue, or any).
    Talk {
        npc: String,
        #[serde(default)]
        dialogue: Option<String>,
    },
    /// Open chests (in a zone, or anywhere).
    Chest {
        #[serde(default)]
        zone: Option<String>,
    },
    /// Break pots / crates.
    Break,
    /// Do something (tutorial, challenges).
    Action {
        action: Action,
    },
    /// A flag is set.
    Flag {
        flag: String,
    },
    /// Be in a zone with another player.
    Party,
    /// Gather items from resource nodes (a gathering skill and / or an item; any if absent);
    /// counts items.
    Gather {
        #[serde(default)]
        skill: Option<String>,
        #[serde(default)]
        item: Option<u16>,
    },
    /// Land fish (an item, or any).
    Catch {
        #[serde(default)]
        item: Option<u16>,
    },
    /// Make things at a production station (a production skill / a recipe id, or any); counts
    /// what was made.
    Produce {
        #[serde(default)]
        skill: Option<String>,
        #[serde(default)]
        recipe: Option<String>,
    },
    /// Cook a camp-fire feast (with `with_ally`: someone else eats it too).
    Feast {
        #[serde(default)]
        with_ally: bool,
    },
    /// Land co-op combos (Kindred Strike: hit an enemy carrying a status an ally put on it).
    Combo,
    /// Finish a face-to-face trade with another player.
    Trade,
    /// Complete a world event (of a kind: `vigil`, `hunt`, `rush`; any if absent), with
    /// `with_ally`: together with at least one other player.
    WorldEvent {
        #[serde(default)]
        kind: Option<String>,
        #[serde(default)]
        with_ally: bool,
    },
    /// Play an instrument; `tune` a certain written tune, `near` like an emote's.
    Music {
        what: MusicDeed,
        #[serde(default)]
        tune: Option<String>,
        #[serde(default)]
        near: Option<String>,
    },
}

fn two() -> f32 {
    2.0
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Objective {
    #[serde(flatten)]
    pub kind: ObjKind,
    /// Shown in the log/tracker; `{jump}` style tokens become the bound key.
    pub text: String,
    #[serde(default = "one_u32")]
    pub count: u32,
    /// Doesn't block the step.
    #[serde(default)]
    pub optional: bool,
    /// Done beforehand counts too ([`Early`]).
    #[serde(default)]
    pub early: Option<Early>,
}

/// What this objective asks for may have been done on the way to whoever asks: during the quest named
/// here, or in an earlier step of its own. That sets a flag, which a dialogue can speak of.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Early {
    pub quest: String,
    pub flag: String,
}

fn one_u32() -> u32 {
    1
}

impl Objective {
    /// Objectives checked against the current state every tick (rather than counted events).
    pub fn is_state(&self) -> bool {
        matches!(
            self.kind,
            ObjKind::Enter { .. }
                | ObjKind::Reach { .. }
                | ObjKind::Collect { .. }
                | ObjKind::SkillLevel { .. }
                | ObjKind::Flag { .. }
                | ObjKind::Party
                | ObjKind::Discover {
                    what: DiscoverWhat::Zone | DiscoverWhat::Waypoint,
                    ..
                }
                | ObjKind::Kill {
                    kind: Some(_),
                    boss: true,
                    ..
                }
        )
    }

    pub fn is_talk(&self) -> bool {
        matches!(self.kind, ObjKind::Talk { .. } | ObjKind::Deliver { .. })
    }

    /// Zone this objective points at on the world map, if any.
    pub fn zone(&self) -> Option<&str> {
        match &self.kind {
            ObjKind::Kill { zone, .. } | ObjKind::Chest { zone } | ObjKind::Emote { zone, .. } => {
                zone.as_deref()
            }
            ObjKind::Enter { zone } | ObjKind::Reach { zone, .. } | ObjKind::Race { zone, .. } => {
                Some(zone)
            }
            ObjKind::Discover {
                what: DiscoverWhat::Waypoint | DiscoverWhat::Zone | DiscoverWhat::Lamp,
                id,
            } => id.as_deref(),
            _ => None,
        }
    }

    /// NPC this objective sends the player to, if any.
    pub fn npc(&self) -> Option<&str> {
        match &self.kind {
            ObjKind::Talk { npc, .. } | ObjKind::Deliver { npc, .. } => Some(npc),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Step {
    /// What to do now, one short line (the tracker's header).
    pub text: String,
    pub objectives: Vec<Objective>,
    /// Run when the step completes.
    #[serde(default, rename = "do")]
    pub effects: Vec<Effect>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Rewards {
    pub coins: u32,
    /// `[item, count]`.
    pub items: Vec<(u16, u16)>,
    pub title: Option<String>,
    pub dye: Option<String>,
    pub waypoint: Option<String>,
    /// Skill XP (fixed skills; a chosen skill is a turn-in dialogue choice with an `xp` effect).
    pub xp: Vec<XpReward>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct XpReward {
    pub skill: String,
    pub rate: String,
    #[serde(default = "one")]
    pub mul: f32,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct QuestDef {
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub kind: QuestKind,
    /// Story act (1-3; 0 = anytime).
    #[serde(default)]
    pub act: u8,
    /// Order within the main chain / the log.
    #[serde(default)]
    pub order: u32,
    /// NPC who gives it (log, markers).
    pub giver: String,
    /// One or two sentences for the log.
    pub summary: String,
    /// Part of the first-run tutorial (skipped for returning players).
    #[serde(default)]
    pub onboarding: bool,
    pub steps: Vec<Step>,
    #[serde(default)]
    pub rewards: Rewards,
    /// Started automatically when this one completes.
    #[serde(default)]
    pub next: Option<String>,
    /// Side quests: shown as available ("!") over the giver when this holds.
    #[serde(default)]
    pub available: Option<Cond>,
}

impl QuestDef {
    pub fn is_main(&self) -> bool {
        self.kind == QuestKind::Main
    }
}

/// Quest XP rates (`skills.json` `quest_xp`).
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct QuestXp {
    /// Named bases (flat, scaled with the skill's level like other flat sources).
    pub rates: BTreeMap<String, f32>,
    /// Objective progress feeds a skill: objective type -> skill id (rate `objective`).
    pub objective_skill: BTreeMap<String, String>,
    /// Meeting an NPC for the first time: skill id (rate `met`).
    pub met_skill: String,
}

impl QuestXp {
    pub fn rate(&self, name: &str) -> f32 {
        self.rates.get(name).copied().unwrap_or(0.0)
    }
}

/// Everything the quest/dialogue system reads.
#[derive(Debug, Clone, Default)]
pub struct QuestCatalog {
    pub npcs: BTreeMap<String, NpcDef>,
    pub dialogues: BTreeMap<String, Dialogue>,
    pub quests: BTreeMap<String, QuestDef>,
    pub xp: QuestXp,
}

#[derive(Deserialize)]
struct NpcFile {
    npcs: Vec<NpcDef>,
}

#[derive(Deserialize)]
struct DialogueFile {
    dialogues: BTreeMap<String, Dialogue>,
}

#[derive(Deserialize)]
struct QuestFile {
    quests: BTreeMap<String, QuestDef>,
}

#[derive(Deserialize, Default)]
struct SkillsQuestPart {
    #[serde(default)]
    quest_xp: QuestXp,
}

impl QuestCatalog {
    /// Parses the three files plus the `quest_xp` part of `skills.json`; checks internal
    /// references (dialogue lines, speakers, rules, quest chains).
    pub fn parse(npcs: &str, dialogue: &str, quests: &str, skills: &str) -> Result<Self, String> {
        let n: NpcFile = serde_json::from_str(npcs).map_err(|e| format!("npcs.json: {e}"))?;
        let d: DialogueFile =
            serde_json::from_str(dialogue).map_err(|e| format!("dialogue.json: {e}"))?;
        let q: QuestFile = serde_json::from_str(quests).map_err(|e| format!("quests.json: {e}"))?;
        let s: SkillsQuestPart =
            serde_json::from_str(skills).map_err(|e| format!("skills.json: {e}"))?;
        let mut cat = QuestCatalog {
            xp: s.quest_xp,
            ..Default::default()
        };
        for npc in n.npcs {
            if cat.npcs.insert(npc.id.clone(), npc).is_some() {
                return Err("npcs.json: repeated npc id".into());
            }
        }
        cat.dialogues = d.dialogues;
        for (id, mut q) in q.quests {
            q.id = id.clone();
            cat.quests.insert(id, q);
        }
        cat.check()?;
        Ok(cat)
    }

    /// Internal consistency (the full content lint, which needs the world and items, lives in
    /// the tests).
    fn check(&self) -> Result<(), String> {
        for (id, d) in &self.dialogues {
            if !self.npcs.contains_key(&d.npc) {
                return Err(format!("dialogue {id}: unknown npc `{}`", d.npc));
            }
            if d.lines.is_empty() {
                return Err(format!("dialogue {id}: no lines"));
            }
            for l in &d.lines {
                if let Some(w) = &l.who
                    && w != "player"
                    && !self.npcs.contains_key(w)
                {
                    return Err(format!("dialogue {id}: unknown speaker `{w}`"));
                }
                let targets = l
                    .goto
                    .iter()
                    .chain(l.choices.iter().filter_map(|c| c.goto.as_ref()));
                for t in targets {
                    if t != "end" && d.index_of(t).is_none() {
                        return Err(format!("dialogue {id}: goto to missing line `{t}`"));
                    }
                }
                for e in l
                    .effects
                    .iter()
                    .chain(l.choices.iter().flat_map(|c| &c.effects))
                {
                    self.check_effect(e)
                        .map_err(|e| format!("dialogue {id}: {e}"))?;
                }
            }
        }
        for n in self.npcs.values() {
            for r in &n.dialogue {
                if !self.dialogues.contains_key(&r.start) {
                    return Err(format!("npc {}: unknown dialogue `{}`", n.id, r.start));
                }
            }
        }
        for q in self.quests.values() {
            if !self.npcs.contains_key(&q.giver) {
                return Err(format!("quest {}: unknown giver `{}`", q.id, q.giver));
            }
            if q.steps.is_empty() {
                return Err(format!("quest {}: no steps", q.id));
            }
            if let Some(n) = &q.next
                && !self.quests.contains_key(n)
            {
                return Err(format!("quest {}: unknown next quest `{n}`", q.id));
            }
            for (i, st) in q.steps.iter().enumerate() {
                if st.objectives.iter().all(|o| o.optional) {
                    return Err(format!("quest {} step {i}: no required objective", q.id));
                }
                for o in &st.objectives {
                    if let Some(n) = o.npc()
                        && !self.npcs.contains_key(n)
                    {
                        return Err(format!("quest {} step {i}: unknown npc `{n}`", q.id));
                    }
                    if o.count == 0 {
                        return Err(format!("quest {} step {i}: count 0", q.id));
                    }
                    if let ObjKind::Talk {
                        dialogue: Some(d), ..
                    } = &o.kind
                        && !self.dialogues.contains_key(d)
                    {
                        return Err(format!("quest {} step {i}: unknown dialogue `{d}`", q.id));
                    }
                }
                for e in &st.effects {
                    self.check_effect(e)
                        .map_err(|e| format!("quest {}: {e}", q.id))?;
                }
            }
            for x in &q.rewards.xp {
                if !self.xp.rates.contains_key(&x.rate) {
                    return Err(format!("quest {}: unknown xp rate `{}`", q.id, x.rate));
                }
            }
        }
        Ok(())
    }

    fn check_effect(&self, e: &Effect) -> Result<(), String> {
        match e {
            Effect::Start(q) | Effect::Retry(q) if !self.quests.contains_key(q) => {
                Err(format!("unknown quest `{q}`"))
            }
            Effect::Xp { rate, .. } if !self.xp.rates.contains_key(rate) => {
                Err(format!("unknown xp rate `{rate}`"))
            }
            _ => Ok(()),
        }
    }

    pub fn npc(&self, id: &str) -> Option<&NpcDef> {
        self.npcs.get(id)
    }

    pub fn quest(&self, id: &str) -> Option<&QuestDef> {
        self.quests.get(id)
    }

    pub fn dialogue(&self, id: &str) -> Option<&Dialogue> {
        self.dialogues.get(id)
    }

    /// The main chain in order.
    pub fn main_chain(&self) -> Vec<&QuestDef> {
        let mut v: Vec<&QuestDef> = self.quests.values().filter(|q| q.is_main()).collect();
        v.sort_by_key(|q| q.order);
        v
    }

    /// The NPC who should be speaking `line` of dialogue `d`.
    pub fn speaker<'a>(&'a self, d: &'a Dialogue, line: &'a Line) -> &'a str {
        line.who.as_deref().unwrap_or(&d.npc)
    }
}

static CATALOG: OnceLock<QuestCatalog> = OnceLock::new();

/// Installs the catalogue from the game's data files (call once at startup).
pub fn install(npcs: &str, dialogue: &str, quests: &str, skills: &str) -> Result<(), String> {
    let cat = QuestCatalog::parse(npcs, dialogue, quests, skills)?;
    CATALOG
        .set(cat)
        .map_err(|_| "quest catalogue already installed".to_owned())
}

/// The installed catalogue (the embedded files if none was installed).
/// Every quest id (tests of other catalogues that name quests).
#[cfg(test)]
pub fn quest_known(id: &str) -> bool {
    quests().quest(id).is_some()
}

pub fn quests() -> &'static QuestCatalog {
    CATALOG.get_or_init(|| {
        QuestCatalog::parse(
            NPCS_EMBEDDED,
            DIALOGUE_EMBEDDED,
            QUESTS_EMBEDDED,
            super::super::skills::data::SKILLS_EMBEDDED,
        )
        .expect("embedded quest data parses")
    })
}
