//! Quest / dialogue engine tests and the content lint (every quest completable, references
//! valid, the main chain without dead ends).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use super::data::*;
use super::dialogue::{self, Run};
use super::places;
use super::state::*;
use crate::logic::character::Character;
use crate::logic::dev::quest_setup;
use crate::logic::world::WorldDef;
use crate::logic::zone::ObjKind as ZObj;

// ---------------------------------------------------------------------------------------------
// A fake world
// ---------------------------------------------------------------------------------------------

#[derive(Debug, Clone, Default)]
struct Mock {
    zone: String,
    pos: (f32, f32),
    skills: BTreeMap<String, u16>,
    items: BTreeMap<u16, u32>,
    bosses: BTreeSet<String>,
    coins: u32,
    allies: usize,
    now: u64,
    zones: BTreeSet<String>,
    waypoints: BTreeSet<String>,
}

impl QuestWorld for Mock {
    fn skill_level(&self, id: &str) -> u16 {
        self.skills.get(id).copied().unwrap_or(1)
    }
    fn item_count(&self, item: u16) -> u32 {
        self.items.get(&item).copied().unwrap_or(0)
    }
    fn take_items(&mut self, item: u16, n: u32) -> bool {
        let have = self.item_count(item);
        if have < n {
            return false;
        }
        self.items.insert(item, have - n);
        true
    }
    fn boss_defeated(&self, kind: &str) -> bool {
        self.bosses.contains(kind)
    }
    fn coins(&self) -> u32 {
        self.coins
    }
    fn zone(&self) -> &str {
        &self.zone
    }
    fn tile_pos(&self) -> (f32, f32) {
        self.pos
    }
    fn allies_here(&self) -> usize {
        self.allies
    }
    fn now(&self) -> u64 {
        self.now
    }
    fn discovered(&self, what: DiscoverWhat, id: Option<&str>) -> u32 {
        let set = match what {
            DiscoverWhat::Zone => &self.zones,
            DiscoverWhat::Waypoint => &self.waypoints,
            _ => return 0,
        };
        match id {
            Some(z) => u32::from(set.contains(z)),
            None => set.len() as u32,
        }
    }
}

impl Mock {
    fn new() -> Self {
        Mock {
            zone: "hub".into(),
            now: 1_000_000,
            ..Default::default()
        }
    }
    fn go(&mut self, zone: &str) {
        self.zone = zone.to_owned();
        self.zones.insert(zone.to_owned());
    }
}

// ---------------------------------------------------------------------------------------------
// A small synthetic catalogue: one quest per objective type
// ---------------------------------------------------------------------------------------------

const T_NPCS: &str = r#"{"npcs": [
  {"id": "ann", "name": "Ann", "dialogue": [
     {"when": {"ready": "deliver"}, "start": "ann_turnin"},
     {"start": "ann_hi"}]},
  {"id": "bob", "name": "Bob", "dialogue": [{"start": "bob_hi"}]}
]}"#;

const T_DIALOGUE: &str = r#"{"dialogues": {
  "ann_hi": {"npc": "ann", "lines": [
     {"say": "Hello.", "alt": [{"when": {"flag": "friend"}, "say": "Hello, friend."}]},
     {"say": "Help me?", "choices": [
        {"say": "Yes", "do": [{"start": "kill"}], "goto": "yes"},
        {"say": "Rich answer", "when": {"coins": 100}, "goto": "rich"},
        {"say": "No"}]},
     {"id": "yes", "say": "Thanks!", "do": [{"flag": "friend"}], "end": true},
     {"id": "rich", "say": "Oh.", "who": "bob"}
  ]},
  "ann_turnin": {"npc": "ann", "lines": [{"say": "My things!"}]},
  "bob_hi": {"npc": "bob", "lines": [{"say": "Hm.", "goto": "end"}, {"say": "never"}]}
}}"#;

const T_QUESTS: &str = r#"{"quests": {
  "kill": {"name": "K", "kind": "side", "giver": "ann", "summary": "",
    "steps": [{"text": "s", "objectives": [
       {"type": "kill", "kind": "grub", "count": 2, "text": "grubs"},
       {"type": "kill", "elite": true, "text": "an elite", "optional": true}]}],
    "rewards": {"coins": 5}, "next": "boss"},
  "boss": {"name": "B", "kind": "main", "order": 2, "giver": "ann", "summary": "",
    "steps": [{"text": "s", "objectives": [{"type": "kill", "kind": "colossus", "boss": true, "text": "b"}]}]},
  "enter": {"name": "E", "kind": "side", "giver": "ann", "summary": "",
    "steps": [{"text": "s", "objectives": [
       {"type": "enter", "zone": "a", "text": "a"}, {"type": "enter", "zone": "b", "text": "b"}]}]},
  "discover": {"name": "D", "kind": "side", "giver": "ann", "summary": "",
    "steps": [{"text": "s", "objectives": [
       {"type": "discover", "what": "zone", "count": 3, "text": "z"},
       {"type": "discover", "what": "waypoint", "id": "w", "text": "w"},
       {"type": "discover", "what": "secret", "text": "s"},
       {"type": "discover", "what": "lever", "id": "a", "text": "l"}]}]},
  "reach": {"name": "R", "kind": "side", "giver": "ann", "summary": "",
    "steps": [{"text": "s", "objectives": [{"type": "reach", "zone": "a", "x": 10, "y": 5, "text": "r"}]}]},
  "race": {"name": "Ra", "kind": "side", "giver": "ann", "summary": "",
    "steps": [{"text": "s", "objectives": [{"type": "race", "zone": "b", "secs": 10, "text": "r"}]}]},
  "collect": {"name": "C", "kind": "side", "giver": "ann", "summary": "",
    "steps": [{"text": "s", "objectives": [{"type": "collect", "item": 951, "count": 3, "text": "c"}]},
              {"text": "t", "objectives": [{"type": "talk", "npc": "bob", "text": "t"}]}]},
  "deliver": {"name": "De", "kind": "side", "giver": "ann", "summary": "",
    "steps": [{"text": "s", "objectives": [
       {"type": "chest", "text": "c"},
       {"type": "deliver", "item": 953, "npc": "ann", "count": 2, "text": "d"}]}]},
  "forge": {"name": "F", "kind": "side", "giver": "ann", "summary": "",
    "steps": [{"text": "s", "objectives": [
       {"type": "craft", "text": "c"}, {"type": "upgrade", "text": "u"}, {"type": "salvage", "text": "s"},
       {"type": "buy", "text": "b"}, {"type": "sell", "text": "s"}, {"type": "break", "text": "b"},
       {"type": "chest", "zone": "a", "text": "c"}]}]},
  "skills": {"name": "S", "kind": "side", "giver": "ann", "summary": "",
    "steps": [{"text": "s", "objectives": [
       {"type": "skill_level", "skill": "tending", "level": 5, "text": "t"},
       {"type": "buy_node", "skill": "stride", "count": 2, "text": "b"},
       {"type": "ability", "count": 2, "text": "a"},
       {"type": "ability", "ability": "mend", "text": "m"}]}]},
  "social": {"name": "So", "kind": "side", "giver": "ann", "summary": "",
    "steps": [{"text": "s", "objectives": [
       {"type": "revive", "text": "r"},
       {"type": "emote", "emote": "wave", "zone": "a", "near": "waypoint", "text": "e"},
       {"type": "party", "text": "p"},
       {"type": "kill", "with_ally": true, "text": "k"}]}]},
  "tut": {"name": "Tu", "kind": "main", "order": 1, "giver": "ann", "summary": "", "onboarding": true,
    "steps": [{"text": "s", "objectives": [
       {"type": "action", "action": "jump", "count": 2, "text": "j"},
       {"type": "talk", "npc": "ann", "dialogue": "ann_hi", "text": "t"}]}],
    "next": "boss"},
  "flag": {"name": "Fl", "kind": "side", "giver": "ann", "summary": "", "available": {"done": "tut"},
    "steps": [{"text": "s", "objectives": [{"type": "flag", "flag": "friend", "text": "f"}],
               "do": [{"flag": "flagged"}]}]}
}}"#;

const T_SKILLS: &str = r#"{"quest_xp": {"rates": {"small": 10}}}"#;

fn tcat() -> QuestCatalog {
    QuestCatalog::parse(T_NPCS, T_DIALOGUE, T_QUESTS, T_SKILLS).expect("test catalogue")
}

fn count(s: &QuestSave, q: &str, i: usize) -> u32 {
    s.active[q].counts[i]
}

#[test]
fn kill_objectives_optional_and_chain() {
    let cat = tcat();
    let (mut s, mut w) = (QuestSave::default(), Mock::new());
    s.start(&cat, "kill", &mut w);
    let grub = QuestEvent::Kill {
        kind: "grub".into(),
        elite: false,
        boss: false,
    };
    let other = QuestEvent::Kill {
        kind: "moth".into(),
        elite: false,
        boss: false,
    };
    assert!(s.wants_kill(&cat, &grub, &w) && !s.wants_kill(&cat, &other, &w));
    s.on_event(&cat, &other, &mut w);
    assert_eq!(count(&s, "kill", 0), 0, "other kinds don't count");
    s.on_event(&cat, &grub, &mut w);
    assert_eq!(count(&s, "kill", 0), 1);
    // The optional elite isn't needed; the next quest starts and is tracked (main).
    let notes = s.on_event(&cat, &grub, &mut w);
    assert!(notes.contains(&Note::Completed("kill".into())), "{notes:?}");
    assert!(notes.contains(&Note::Started("boss".into())));
    assert!(!s.wants_kill(&cat, &grub, &w), "done: no more wanted");
    assert!(s.is_done("kill") && s.is_active("boss"));
    assert_eq!(s.tracked.as_deref(), Some("boss"));
    // Boss kills are state: a boss already beaten counts at once.
    w.bosses.insert("colossus".into());
    let notes = s.tick(&cat, 0.1, &mut w);
    assert!(notes.contains(&Note::Completed("boss".into())));
    assert_eq!(s.tracked, None);
}

#[test]
fn elite_and_boss_flags_filter_kills() {
    let cat = tcat();
    let (mut s, mut w) = (QuestSave::default(), Mock::new());
    s.start(&cat, "kill", &mut w);
    s.on_event(
        &cat,
        &QuestEvent::Kill {
            kind: "moth".into(),
            elite: true,
            boss: false,
        },
        &mut w,
    );
    assert_eq!(count(&s, "kill", 1), 1, "elite of any kind");
    assert_eq!(count(&s, "kill", 0), 0);
}

#[test]
fn enter_latches_across_zones() {
    let cat = tcat();
    let (mut s, mut w) = (QuestSave::default(), Mock::new());
    s.start(&cat, "enter", &mut w);
    w.go("a");
    s.tick(&cat, 0.1, &mut w);
    assert_eq!(count(&s, "enter", 0), 1);
    w.go("b");
    let n = s.tick(&cat, 0.1, &mut w);
    assert!(
        n.contains(&Note::Completed("enter".into())),
        "both entered in turn"
    );
}

#[test]
fn discover_state_and_events() {
    let cat = tcat();
    let (mut s, mut w) = (QuestSave::default(), Mock::new());
    w.go("x");
    w.go("y");
    s.start(&cat, "discover", &mut w);
    assert_eq!(count(&s, "discover", 0), 2, "zones already known count");
    w.go("z");
    w.waypoints.insert("w".into());
    s.tick(&cat, 0.1, &mut w);
    assert_eq!(count(&s, "discover", 0), 3);
    assert_eq!(count(&s, "discover", 1), 1);
    // A zone discovery event doesn't double count the state objective.
    s.on_event(
        &cat,
        &QuestEvent::Discover {
            what: DiscoverWhat::Zone,
            zone: "q".into(),
        },
        &mut w,
    );
    assert_eq!(count(&s, "discover", 0), 3);
    s.on_event(
        &cat,
        &QuestEvent::Discover {
            what: DiscoverWhat::Lever,
            zone: "b".into(),
        },
        &mut w,
    );
    assert_eq!(count(&s, "discover", 3), 0, "lever in the wrong zone");
    s.on_event(
        &cat,
        &QuestEvent::Discover {
            what: DiscoverWhat::Secret,
            zone: "b".into(),
        },
        &mut w,
    );
    let n = s.on_event(
        &cat,
        &QuestEvent::Discover {
            what: DiscoverWhat::Lever,
            zone: "a".into(),
        },
        &mut w,
    );
    assert!(n.contains(&Note::Completed("discover".into())));
}

#[test]
fn reach_needs_the_place() {
    let cat = tcat();
    let (mut s, mut w) = (QuestSave::default(), Mock::new());
    s.start(&cat, "reach", &mut w);
    w.go("a");
    w.pos = (2.0, 6.0);
    s.tick(&cat, 0.1, &mut w);
    assert!(s.is_active("reach"));
    w.pos = (10.5, 6.0);
    s.tick(&cat, 0.1, &mut w);
    assert!(s.is_done("reach"));
}

/// Where a companion shows the way to: what is to be done now, not who to report to afterwards.
#[test]
fn goal_places_are_the_open_objectives() {
    let place = |npc: Option<&str>, homes: &[&str], at| GoalPlace {
        npc: npc.map(str::to_owned),
        homes: homes.iter().map(|h| (*h).to_owned()).collect(),
        at,
    };
    let cat = tcat();
    let (mut s, mut w) = (QuestSave::default(), Mock::new());
    assert!(s.goal_places(&cat, "reach").is_empty(), "not started");
    assert!(s.goal_places(&cat, "no_such_quest").is_empty());
    // The very spot.
    s.start(&cat, "reach", &mut w);
    let spot = crate::logic::zone::cell_feet(10, 5);
    assert_eq!(
        s.goal_places(&cat, "reach"),
        [place(None, &["a"], Some(spot))]
    );
    // Two zones; the one entered is off the list.
    s.start(&cat, "enter", &mut w);
    let both = [place(None, &["a"], None), place(None, &["b"], None)];
    assert_eq!(s.goal_places(&cat, "enter"), both);
    w.go("a");
    s.tick(&cat, 0.1, &mut w);
    assert_eq!(s.goal_places(&cat, "enter"), both[1..]);
    // Collecting has no place; then somebody has (their zones are for the caller to fill in).
    s.start(&cat, "collect", &mut w);
    assert!(s.goal_places(&cat, "collect").is_empty());
    w.items.insert(951, 3);
    s.tick(&cat, 0.1, &mut w);
    assert_eq!(
        s.goal_places(&cat, "collect"),
        [place(Some("bob"), &[], None)]
    );
    // The wickling's quest: out along the walk, then back to Odile.
    let cat = quests();
    let mut s = QuestSave::default();
    s.start(cat, "candle_ends", &mut w);
    let way = s.goal_places(cat, "candle_ends");
    assert_eq!(way.len(), 1);
    assert_eq!(way[0].homes, ["mossgate_walk"]);
    let at = way[0].at.expect("a spot");
    w.go("mossgate_walk");
    w.pos = (at.x / 16.0, at.y / 16.0);
    s.tick(cat, 0.1, &mut w);
    let back = s.goal_places(cat, "candle_ends");
    assert_eq!(back, [place(Some("odile"), &[], None)]);
}

/// The scripted player finds the choices that lead to a quest, also over several lines.
#[test]
fn choices_lead_to_the_quests_they_offer() {
    let cat = quests();
    let (run, _) = Run::start(cat, "odile_greet").unwrap();
    let lines = &cat.dialogue("odile_greet").unwrap().lines;
    let line = lines.iter().position(|l| !l.choices.is_empty()).unwrap();
    let run = Run { line, ..run };
    let offering = |q: &str| -> Vec<&str> {
        let c = &lines[line].choices;
        (0..c.len())
            .filter(|i| run.offers(cat, *i, q))
            .map(|i| c[i].say.as_str())
            .collect()
    };
    assert_eq!(offering("candle_ends"), ["You look worried."]);
    assert_eq!(offering("odile_ledger").len(), 1);
    assert!(offering("the_dimming").is_empty());
    // Tamsin takes three lines to come to the point.
    let (run, _) = Run::start(cat, "tamsin_greet").unwrap();
    let choices = &cat.dialogue("tamsin_greet").unwrap().lines[0].choices;
    let offers = (0..choices.len()).filter(|i| run.offers(cat, *i, "short_legs"));
    let said: Vec<&str> = offers.map(|i| choices[i].say.as_str()).collect();
    assert_eq!(said, ["What are all those scraps?"]);
}

#[test]
fn race_fails_and_retries() {
    let cat = tcat();
    let (mut s, mut w) = (QuestSave::default(), Mock::new());
    s.start(&cat, "race", &mut w);
    let mut failed = false;
    for _ in 0..12 {
        failed |= s
            .tick(&cat, 1.0, &mut w)
            .contains(&Note::RaceFailed("race".into()));
    }
    assert!(failed);
    assert!(s.check(&cat, &Cond::Failed("race".into()), &w));
    w.go("b");
    s.tick(&cat, 0.1, &mut w);
    assert!(s.is_active("race"), "too late");
    w.go("hub");
    s.retry(&cat, "race");
    assert!(!s.check(&cat, &Cond::Failed("race".into()), &w));
    s.tick(&cat, 3.0, &mut w);
    w.go("b");
    s.tick(&cat, 3.0, &mut w);
    assert!(s.is_done("race"));
}

#[test]
fn collect_goes_back_and_talk_waits_for_the_rest() {
    let cat = tcat();
    let (mut s, mut w) = (QuestSave::default(), Mock::new());
    s.start(&cat, "collect", &mut w);
    w.items.insert(951, 2);
    s.tick(&cat, 0.1, &mut w);
    assert_eq!(count(&s, "collect", 0), 2);
    w.items.insert(951, 1);
    s.tick(&cat, 0.1, &mut w);
    assert_eq!(count(&s, "collect", 0), 1, "items can go back");
    w.items.insert(951, 3);
    s.tick(&cat, 0.1, &mut w);
    assert_eq!(s.active["collect"].step, 1);
    let talk = QuestEvent::Talk {
        npc: "bob".into(),
        dialogue: "bob_hi".into(),
    };
    s.on_event(&cat, &talk, &mut w);
    assert!(s.is_done("collect"));
}

#[test]
fn deliveries_take_items_and_only_after_the_rest() {
    let cat = tcat();
    let (mut s, mut w) = (QuestSave::default(), Mock::new());
    s.start(&cat, "deliver", &mut w);
    w.items.insert(953, 5);
    let talk = QuestEvent::Talk {
        npc: "ann".into(),
        dialogue: "ann_hi".into(),
    };
    // Not ready yet (the chest first): nothing taken, no turn-in dialogue.
    s.on_event(&cat, &talk, &mut w);
    assert_eq!(w.item_count(953), 5);
    assert_eq!(
        dialogue::pick(&cat, &s, "ann", &w).as_deref(),
        Some("ann_hi")
    );
    s.on_event(&cat, &QuestEvent::Chest, &mut w);
    assert_eq!(
        dialogue::pick(&cat, &s, "ann", &w).as_deref(),
        Some("ann_turnin")
    );
    // Without the items, no turn-in either.
    w.items.insert(953, 1);
    assert_eq!(
        dialogue::pick(&cat, &s, "ann", &w).as_deref(),
        Some("ann_hi")
    );
    w.items.insert(953, 5);
    let n = s.on_event(&cat, &talk, &mut w);
    assert!(n.contains(&Note::Delivered {
        item: 953,
        n: 2,
        npc: "ann".into()
    }));
    assert_eq!(w.item_count(953), 3, "only what was asked is taken");
    assert!(s.is_done("deliver"));
}

#[test]
fn forge_trade_and_misc_events() {
    let cat = tcat();
    let (mut s, mut w) = (QuestSave::default(), Mock::new());
    s.start(&cat, "forge", &mut w);
    for ev in [
        QuestEvent::Craft,
        QuestEvent::Upgrade,
        QuestEvent::Salvage,
        QuestEvent::Buy,
        QuestEvent::Sell,
        QuestEvent::Break,
        QuestEvent::Chest,
    ] {
        s.on_event(&cat, &ev, &mut w);
    }
    assert!(s.is_active("forge"), "the chest was in the wrong zone");
    w.go("a");
    s.on_event(&cat, &QuestEvent::Chest, &mut w);
    assert!(s.is_done("forge"));
}

#[test]
fn skills_nodes_and_abilities() {
    let cat = tcat();
    let (mut s, mut w) = (QuestSave::default(), Mock::new());
    s.start(&cat, "skills", &mut w);
    let node = |sk: &str| QuestEvent::BuyNode { skill: sk.into() };
    let ab = |id: &str| QuestEvent::Ability { id: id.into() };
    s.on_event(&cat, &node("vaulting"), &mut w);
    s.on_event(&cat, &node("stride"), &mut w);
    s.on_event(&cat, &node("stride"), &mut w);
    assert_eq!(count(&s, "skills", 1), 2);
    s.on_event(&cat, &ab("mend"), &mut w);
    s.on_event(&cat, &ab("special"), &mut w);
    assert_eq!(
        count(&s, "skills", 2),
        0,
        "Hearthmend / specials aren't 'any ability'"
    );
    assert_eq!(count(&s, "skills", 3), 1);
    s.on_event(&cat, &ab("cinder_bolt"), &mut w);
    s.on_event(&cat, &ab("moonhook"), &mut w);
    assert!(s.is_active("skills"));
    w.skills.insert("tending".into(), 5);
    s.tick(&cat, 0.1, &mut w);
    assert!(s.is_done("skills"));
}

#[test]
fn social_objectives() {
    let cat = tcat();
    let (mut s, mut w) = (QuestSave::default(), Mock::new());
    s.start(&cat, "social", &mut w);
    s.on_event(&cat, &QuestEvent::Revive, &mut w);
    let wave = |near: &[&str]| QuestEvent::Emote {
        name: "wave".into(),
        near: near.iter().map(|s| s.to_string()).collect(),
    };
    w.go("a");
    s.on_event(&cat, &wave(&[]), &mut w);
    assert_eq!(count(&s, "social", 1), 0, "not at the waypoint");
    s.on_event(&cat, &wave(&["waypoint"]), &mut w);
    assert_eq!(count(&s, "social", 1), 1);
    let kill = QuestEvent::Kill {
        kind: "grub".into(),
        elite: false,
        boss: false,
    };
    s.on_event(&cat, &kill, &mut w);
    assert_eq!(count(&s, "social", 3), 0, "alone");
    w.allies = 1;
    s.on_event(&cat, &kill, &mut w);
    s.tick(&cat, 0.1, &mut w);
    assert!(s.is_done("social"));
}

#[test]
fn flags_steps_effects_and_availability() {
    let cat = tcat();
    let (mut s, mut w) = (QuestSave::default(), Mock::new());
    assert!(
        s.offers(&cat, "ann", &w).is_empty(),
        "needs the tutorial done"
    );
    s.done.insert("tut".into());
    assert_eq!(s.offers(&cat, "ann", &w), vec!["flag".to_owned()]);
    s.start(&cat, "flag", &mut w);
    s.flags.insert("friend".into());
    s.tick(&cat, 0.1, &mut w);
    assert!(
        s.is_done("flag") && s.flag("flagged"),
        "step `do` flags apply"
    );
}

#[test]
fn conditions() {
    let cat = tcat();
    let (mut s, mut w) = (QuestSave::default(), Mock::new());
    let yes = |s: &QuestSave, w: &Mock, c: Cond| s.check(&cat, &c, w);
    assert!(yes(&s, &w, Cond::New("kill".into())));
    s.start(&cat, "kill", &mut w);
    assert!(yes(&s, &w, Cond::Active("kill".into())));
    assert!(yes(&s, &w, Cond::Step("kill".into(), 0)));
    assert!(!yes(&s, &w, Cond::Step("kill".into(), 1)));
    assert!(!yes(&s, &w, Cond::Done("kill".into())));
    w.skills.insert("stride".into(), 9);
    assert!(yes(
        &s,
        &w,
        Cond::Skill {
            id: "stride".into(),
            level: 9
        }
    ));
    assert!(!yes(
        &s,
        &w,
        Cond::Skill {
            id: "stride".into(),
            level: 10
        }
    ));
    w.items.insert(951, 2);
    assert!(yes(&s, &w, Cond::Item { item: 951, n: 2 }));
    assert!(!yes(&s, &w, Cond::Item { item: 951, n: 3 }));
    w.bosses.insert("colossus".into());
    assert!(yes(&s, &w, Cond::Boss("colossus".into())));
    w.coins = 50;
    assert!(yes(&s, &w, Cond::Coins(50)) && !yes(&s, &w, Cond::Coins(51)));
    let since = Cond::Since {
        npc: "ann".into(),
        secs: 60,
    };
    assert!(yes(&s, &w, since.clone()), "never talked");
    assert!(!yes(&s, &w, Cond::Met("ann".into())));
    assert!(s.record_talk("ann", w.now));
    assert!(!s.record_talk("ann", w.now));
    assert!(yes(&s, &w, Cond::Met("ann".into())));
    assert!(!yes(&s, &w, since.clone()));
    w.now += 61;
    assert!(yes(&s, &w, since));
    let all = Cond::All(vec![
        Cond::Always,
        Cond::Not(Box::new(Cond::Flag("x".into()))),
    ]);
    assert!(yes(&s, &w, all));
    assert!(yes(
        &s,
        &w,
        Cond::Any(vec![Cond::Flag("x".into()), Cond::Always])
    ));
    assert!(!yes(&s, &w, Cond::Onboarding));
    s.start(&cat, "tut", &mut w);
    assert!(yes(&s, &w, Cond::Onboarding));
    // JSON forms.
    let c: Cond = serde_json::from_str(r#"{"skill": {"id": "tending", "level": 5}}"#).unwrap();
    assert_eq!(
        c,
        Cond::Skill {
            id: "tending".into(),
            level: 5
        }
    );
    let c: Cond = serde_json::from_str(r#"{"step": ["q", 2]}"#).unwrap();
    assert_eq!(c, Cond::Step("q".into(), 2));
    let e: Vec<Effect> =
        serde_json::from_str(r#"["skip_onboarding", {"give": {"item": 901, "n": 2}}]"#).unwrap();
    assert_eq!(e[0], Effect::SkipOnboarding);
}

#[test]
fn dialogue_runs_with_conditions_and_choices() {
    let cat = tcat();
    let (mut s, mut w) = (QuestSave::default(), Mock::new());
    let id = dialogue::pick(&cat, &s, "ann", &w).unwrap();
    let (mut run, fx) = Run::start(&cat, &id).unwrap();
    assert!(fx.is_empty());
    let v = run.view(&cat, &s, &w).unwrap();
    assert_eq!((v.speaker.as_str(), v.text.as_str()), ("ann", "Hello."));
    assert!(!run.advance(&cat).ended);
    let v = run.view(&cat, &s, &w).unwrap();
    assert_eq!(v.choices.len(), 2, "the rich answer needs coins");
    w.coins = 100;
    let v = run.view(&cat, &s, &w).unwrap();
    assert_eq!(v.choices.len(), 3);
    let m = run.choose(&cat, 0);
    assert_eq!(
        m.effects,
        vec![Effect::Start("kill".into()), Effect::Flag("friend".into())]
    );
    assert!(!m.ended);
    assert!(run.advance(&cat).ended, "`end` stops");
    s.flags.insert("friend".into());
    let (run, _) = Run::start(&cat, "ann_hi").unwrap();
    assert_eq!(run.view(&cat, &s, &w).unwrap().text, "Hello, friend.");
    // The rich branch: another speaker, then the end of the list.
    let (mut run, _) = Run::start(&cat, "ann_hi").unwrap();
    run.advance(&cat);
    run.choose(&cat, 1);
    assert_eq!(run.view(&cat, &s, &w).unwrap().speaker, "bob");
    assert!(run.advance(&cat).ended);
    // `goto: end` ends; "No" (no goto) ends.
    let (mut run, _) = Run::start(&cat, "bob_hi").unwrap();
    assert!(run.advance(&cat).ended);
    let (mut run, _) = Run::start(&cat, "ann_hi").unwrap();
    run.advance(&cat);
    assert!(run.choose(&cat, 2).ended);
}

#[test]
fn bad_data_is_rejected() {
    let bad = T_DIALOGUE.replace("\"goto\": \"yes\"", "\"goto\": \"nowhere\"");
    assert!(QuestCatalog::parse(T_NPCS, &bad, T_QUESTS, T_SKILLS).is_err());
    let bad = T_QUESTS.replace("\"next\": \"boss\"},", "\"next\": \"nope\"},");
    assert!(QuestCatalog::parse(T_NPCS, T_DIALOGUE, &bad, T_SKILLS).is_err());
    let bad = T_DIALOGUE.replace("\"who\": \"bob\"", "\"who\": \"carl\"");
    assert!(QuestCatalog::parse(T_NPCS, &bad, T_QUESTS, T_SKILLS).is_err());
    let bad = T_QUESTS.replace("\"giver\": \"ann\"", "\"giver\": \"zed\"");
    assert!(QuestCatalog::parse(T_NPCS, T_DIALOGUE, &bad, T_SKILLS).is_err());
}

// ---------------------------------------------------------------------------------------------
// Saves
// ---------------------------------------------------------------------------------------------

#[test]
fn quest_state_survives_a_save_round_trip() {
    let cat = quests();
    let mut c = Character::new("Questy");
    let mut w = Mock::new();
    c.quests.bootstrap(cat, false, &mut w);
    c.quests.on_event(
        cat,
        &QuestEvent::Talk {
            npc: "wick".into(),
            dialogue: "wick_intro".into(),
        },
        &mut w,
    );
    c.quests
        .on_event(cat, &QuestEvent::Action(Action::Jump), &mut w);
    c.quests.flags.insert("jory_friend".into());
    c.quests.record_talk("wick", 42);
    let back = Character::from_json(&c.to_json()).unwrap();
    assert_eq!(back.quests, c.quests);
    assert_eq!(back.quests.active["first_light"].step, 1);
    assert_eq!(back.quests.active["first_light"].counts[1], 1);
}

#[test]
fn old_saves_load_without_quests_and_are_placed_in_the_story() {
    let cat = quests();
    // A v5 save from before quests: no `quests` key.
    let mut c = Character::new("Old");
    c.bosses_defeated.insert("colossus".into());
    let mut v: serde_json::Value = serde_json::from_str(&c.to_json()).unwrap();
    v["character"].as_object_mut().unwrap().remove("quests");
    let old = Character::from_json(&v.to_string()).unwrap();
    assert!(!old.quests.started);
    let mut q = old.quests.clone();
    let mut w = Mock::new();
    w.bosses.insert("colossus".into());
    q.bootstrap(cat, true, &mut w);
    assert!(q.is_active(AFTER_COLOSSUS));
    for m in cat.main_chain() {
        if m.order < cat.quest(AFTER_COLOSSUS).unwrap().order {
            assert!(q.is_done(&m.id), "{} done", m.id);
        }
    }
    assert!(
        q.flag("tamsin_rescued") && q.flag("fen_rescued"),
        "rescues apply"
    );
    assert!(!q.flag("nell_rescued"));
    assert!(!q.onboarding(cat), "no tutorial for returning players");
    // Bootstrap runs once.
    let snapshot = q.clone();
    q.bootstrap(cat, true, &mut w);
    assert_eq!(q, snapshot);

    let mut w = Mock::new();
    w.bosses.insert("kilnwraith".into());
    w.bosses.insert("colossus".into());
    let mut q = QuestSave::default();
    q.bootstrap(cat, true, &mut w);
    assert!(q.is_active(AFTER_KILNWRAITH));
    assert!(q.flag("nell_rescued"));

    let mut q = QuestSave::default();
    q.bootstrap(cat, true, &mut Mock::new());
    assert!(q.is_active(VETERAN_START));

    let mut q = QuestSave::default();
    q.bootstrap(cat, false, &mut Mock::new());
    assert!(q.is_active(FIRST_QUEST) && q.onboarding(cat));
}

#[test]
fn act_four_continues_old_saves_and_bootstraps_after_the_soughmother() {
    let cat = quests();
    // A save that finished Embers Home before act 4 existed: the chain continues on load.
    let mut q = QuestSave::default();
    let mut w = Mock::new();
    w.bosses.insert("kilnwraith".into());
    w.bosses.insert("colossus".into());
    q.bootstrap(cat, true, &mut w);
    q.mark_done(cat, AFTER_KILNWRAITH);
    assert!(!q.is_active("the_draught_below"));
    let json = serde_json::to_string(&q).unwrap();
    let mut old: QuestSave = serde_json::from_str(&json).unwrap();
    assert_eq!(
        old.continue_chains(cat, &mut w),
        vec!["the_draught_below".to_owned()]
    );
    assert!(old.is_active("the_draught_below"));
    // Idempotent, and nothing restarts what is done.
    assert!(old.continue_chains(cat, &mut w).is_empty());
    // A fresh character is not pushed anywhere by it.
    let mut fresh = QuestSave::default();
    assert!(fresh.continue_chains(cat, &mut Mock::new()).is_empty());
    // A returning character who already beat the Soughmother lands on the epilogue.
    let mut w = Mock::new();
    for b in ["colossus", "kilnwraith", "soughmother"] {
        w.bosses.insert(b.into());
    }
    let mut q = QuestSave::default();
    q.bootstrap(cat, true, &mut w);
    assert!(q.is_active(AFTER_SOUGHMOTHER));
    assert!(q.is_done("the_breathing_hall") && q.flag("corra_met"));
}

#[test]
fn act_five_continues_old_saves_and_bootstraps_after_the_falselight() {
    let cat = quests();
    // A save from act 4 that finished First Breath: Corra's well is rising on the next load.
    let mut w = Mock::new();
    for b in ["colossus", "kilnwraith", "soughmother"] {
        w.bosses.insert(b.into());
    }
    let mut q = QuestSave::default();
    q.bootstrap(cat, true, &mut w);
    q.mark_done(cat, AFTER_SOUGHMOTHER);
    let json = serde_json::to_string(&q).unwrap();
    let mut old: QuestSave = serde_json::from_str(&json).unwrap();
    assert_eq!(
        old.continue_chains(cat, &mut w),
        vec!["the_tide_turns".to_owned()]
    );
    assert!(old.continue_chains(cat, &mut w).is_empty());
    // A returning character who already beat the Falselight lands on the epilogue, with Dregs
    // moved to the quay.
    w.bosses.insert("falselight".into());
    let mut q = QuestSave::default();
    q.bootstrap(cat, true, &mut w);
    assert!(q.is_active(AFTER_FALSELIGHT));
    assert!(q.is_done("the_falselight") && q.flag("dregs_met") && q.flag("knows_sparks"));
    assert!(!q.flag("crossing_open"));
}

#[test]
fn act_six_continues_old_saves_and_bootstraps_after_the_counterpoise() {
    let cat = quests();
    // A save from act 5 that finished The Last Crossing: the kettle floats on the next load.
    let mut w = Mock::new();
    for b in ["colossus", "kilnwraith", "soughmother", "falselight"] {
        w.bosses.insert(b.into());
    }
    let mut q = QuestSave::default();
    q.bootstrap(cat, true, &mut w);
    q.mark_done(cat, AFTER_FALSELIGHT);
    let json = serde_json::to_string(&q).unwrap();
    let mut old: QuestSave = serde_json::from_str(&json).unwrap();
    assert_eq!(
        old.continue_chains(cat, &mut w),
        vec!["loose_ends".to_owned()]
    );
    assert!(old.continue_chains(cat, &mut w).is_empty());
    // A returning character who already beat the Counterpoise lands on the epilogue, with
    // Farthing safe in Riggers' Rest.
    w.bosses.insert("counterpoise".into());
    let mut q = QuestSave::default();
    q.bootstrap(cat, true, &mut w);
    assert!(q.is_active(AFTER_COUNTERPOISE));
    assert!(q.is_done("the_counterpoise") && q.flag("farthing_met") && q.flag("knows_hung"));
    assert!(!q.flag("balance_level") && !q.flag("farthing_home"));
}

#[test]
fn act_seven_continues_old_saves_and_bootstraps_after_the_caretaker() {
    let cat = quests();
    // A save from act 6 that finished Even Keel: dust on the lamps on the next load, and nothing
    // it had is taken back.
    let mut w = Mock::new();
    for b in [
        "colossus",
        "kilnwraith",
        "soughmother",
        "falselight",
        "counterpoise",
    ] {
        w.bosses.insert(b.into());
    }
    let mut q = QuestSave::default();
    q.bootstrap(cat, true, &mut w);
    q.mark_done(cat, AFTER_COUNTERPOISE);
    let json = serde_json::to_string(&q).unwrap();
    let mut old: QuestSave = serde_json::from_str(&json).unwrap();
    assert_eq!(
        old.continue_chains(cat, &mut w),
        vec!["dust_on_the_lamps".to_owned()]
    );
    assert!(old.continue_chains(cat, &mut w).is_empty());
    assert!(old.is_done("even_keel") && old.flag("keel_even") && old.flag("farthing_home"));
    // A returning character who already beat the Caretaker lands on the epilogue: Whisk stands by
    // the note, and nothing it leads to has happened yet.
    w.bosses.insert("caretaker".into());
    let mut q = QuestSave::default();
    q.bootstrap(cat, true, &mut w);
    assert!(q.is_active(AFTER_CARETAKER));
    assert!(q.is_done("the_caretaker") && q.flag("whisk_met") && q.flag("knows_nightlight"));
    assert!(q.flag("keel_even") && !q.flag("shutter_open") && !q.flag("whisk_home"));
    let whisk = &cat.npc("whisk").unwrap().appear;
    let at: Vec<&String> = (whisk.iter().filter(|(_, c)| q.check(cat, c, &w)))
        .map(|(z, _)| z)
        .collect();
    assert_eq!(at, ["last_shutter"]);
}

#[test]
fn skipping_the_tutorial() {
    let cat = quests();
    let mut q = QuestSave::default();
    let mut w = Mock::new();
    q.bootstrap(cat, false, &mut w);
    q.skip_onboarding(cat, &mut w);
    assert!(!q.onboarding(cat));
    assert!(q.is_active(VETERAN_START));
    for m in cat.main_chain().iter().filter(|m| m.onboarding) {
        assert!(q.is_done(&m.id));
    }
}

#[test]
fn sanitize_drops_unknown_quests() {
    let cat = quests();
    let mut q = QuestSave::default();
    q.active.insert("gone".into(), QuestProgress::default());
    q.active.insert(
        "first_light".into(),
        QuestProgress {
            step: 99,
            ..Default::default()
        },
    );
    q.tracked = Some("gone".into());
    q.sanitize(cat);
    assert!(!q.active.contains_key("gone"));
    let p = &q.active["first_light"];
    assert_eq!(p.step, 2);
    assert_eq!(
        p.counts.len(),
        cat.quest("first_light").unwrap().steps[2].objectives.len()
    );
    assert_eq!(q.tracked.as_deref(), Some("first_light"));
}

// ---------------------------------------------------------------------------------------------
// Content lint: the game's data
// ---------------------------------------------------------------------------------------------

fn world() -> WorldDef {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../godot/levels");
    WorldDef::load_dir(&dir).unwrap_or_else(|e| panic!("{}", e.join("\n")))
}

/// zone -> npcs placed there.
fn placements(w: &WorldDef) -> BTreeMap<String, Vec<String>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for z in w.zones.values() {
        for o in &z.objects {
            if let ZObj::Npc(id) = &o.kind {
                out.entry(z.id.clone()).or_default().push(id.clone());
            }
        }
    }
    out
}

fn item_ok(i: u16) -> bool {
    crate::logic::items::item_def(i).is_some()
}

#[test]
fn professions_objectives() {
    let q = r#""p": {"name": "P", "kind": "side", "giver": "ann", "summary": "",
      "steps": [{"text": "s", "objectives": [
        {"type": "gather", "skill": "delving", "count": 5, "text": "g"},
        {"type": "catch", "count": 2, "text": "c"},
        {"type": "produce", "skill": "stillwork", "count": 2, "text": "p"},
        {"type": "feast", "with_ally": true, "text": "f"}]}]},"#;
    let q = T_QUESTS.replacen("{\"quests\": {", &format!("{{\"quests\": {{{q}"), 1);
    let cat = QuestCatalog::parse(T_NPCS, T_DIALOGUE, &q, T_SKILLS).unwrap();
    let (mut s, mut w) = (QuestSave::default(), Mock::new());
    s.start(&cat, "p", &mut w);
    let gather = |sk: &str, n| QuestEvent::Gather {
        skill: sk.into(),
        item: 1101,
        count: n,
    };
    s.on_event(&cat, &gather("foraging", 3), &mut w);
    assert_eq!(count(&s, "p", 0), 0, "other skill");
    s.on_event(&cat, &gather("delving", 3), &mut w);
    s.on_event(&cat, &gather("delving", 3), &mut w);
    assert_eq!(count(&s, "p", 0), 5, "counts items, capped");
    s.on_event(&cat, &QuestEvent::Catch { item: 1 }, &mut w);
    s.on_event(&cat, &QuestEvent::Catch { item: 2 }, &mut w);
    let produce = |sk: &str| QuestEvent::Produce {
        skill: sk.into(),
        recipe: "x".into(),
        count: 2,
    };
    s.on_event(&cat, &produce("hearthcraft"), &mut w);
    assert_eq!(count(&s, "p", 2), 0);
    s.on_event(&cat, &produce("stillwork"), &mut w);
    s.on_event(&cat, &QuestEvent::Feast { allies: 0 }, &mut w);
    assert!(s.is_active("p"), "the feast needs an ally");
    s.on_event(&cat, &QuestEvent::Feast { allies: 2 }, &mut w);
    assert!(s.is_done("p"));
}

#[test]
fn every_profession_skill_has_a_quest() {
    let cat = quests();
    for skill in [
        "delving",
        "foraging",
        "angling",
        "scrounging",
        "hearthcraft",
        "stillwork",
    ] {
        assert!(
            crate::logic::skills::skills().skill(skill).is_some(),
            "{skill}"
        );
        let has = cat
            .quests
            .values()
            .any(|q| q.rewards.xp.iter().any(|x| x.skill == skill));
        assert!(has, "no quest trains {skill}");
    }
}

#[test]
fn content_size() {
    let cat = quests();
    assert!(cat.npcs.len() >= 8, "at least 8 NPCs");
    let main = cat.main_chain();
    // (Seven acts: 44. At six it was 37, and the limit 40.)
    assert!(
        (12..=50).contains(&main.len()),
        "main chain 12-50 ({})",
        main.len()
    );
    let side = cat.quests.values().filter(|q| !q.is_main()).count();
    assert!(side >= 15, "15+ side quests ({side})");
}

#[test]
fn content_references_exist() {
    let cat = quests();
    let w = world();
    let enemies: BTreeSet<&str> = crate::logic::enemy_ai::catalog()
        .kinds
        .iter()
        .map(|k| k.key.as_str())
        .collect();
    let skills = crate::logic::skills::skills();
    let kit = crate::logic::kit::data::kit();
    let emotes: Vec<&str> = crate::logic::social::EMOTES.iter().map(|e| e.key).collect();
    let item = |id: u16| crate::logic::items::item_def(id).is_some();
    let zone = |z: &str| w.zones.contains_key(z);
    let waypoint = |z: &str| w.zone(z).is_some_and(|z| z.waypoint().is_some());
    let dye = |d: &str| {
        crate::logic::cosmetics::DYE_CATALOG
            .iter()
            .any(|x| x.id == d)
    };
    let title = |t: &str| crate::logic::compendium::title_name(t).is_some();
    let mut flags_set: BTreeSet<String> = BTreeSet::new();
    flags_set.insert(crate::logic::haul::LIT.to_owned());
    let steps = cat.quests.values().flat_map(|q| &q.steps);
    for e in steps
        .flat_map(|s| &s.objectives)
        .filter_map(|o| o.early.as_ref())
    {
        assert!(cat.quest(&e.quest).is_some(), "{e:?}");
        flags_set.insert(e.flag.clone());
    }
    let mut effects: Vec<(String, &Effect)> = Vec::new();

    for q in cat.quests.values() {
        for (i, st) in q.steps.iter().enumerate() {
            let at = format!("quest {} step {i}", q.id);
            for o in &st.objectives {
                match &o.kind {
                    ObjKind::Kill { kind, zone: z, .. } => {
                        if let Some(k) = kind {
                            assert!(enemies.contains(k.as_str()), "{at}: enemy {k}");
                        }
                        if let Some(z) = z {
                            assert!(zone(z), "{at}: zone {z}");
                        }
                    }
                    ObjKind::Enter { zone: z }
                    | ObjKind::Reach { zone: z, .. }
                    | ObjKind::Race { zone: z, .. } => assert!(zone(z), "{at}: zone {z}"),
                    ObjKind::Discover { what, id: Some(z) } => {
                        assert!(zone(z), "{at}: zone {z}");
                        if *what == DiscoverWhat::Waypoint {
                            assert!(waypoint(z), "{at}: {z} has no waypoint");
                        }
                    }
                    ObjKind::Collect { item: i } | ObjKind::Deliver { item: i, .. } => {
                        assert!(item(*i), "{at}: item {i}")
                    }
                    ObjKind::SkillLevel { skill, .. } => {
                        assert!(skills.skill(skill).is_some(), "{at}: skill {skill}")
                    }
                    ObjKind::BuyNode { skill: Some(s) } => {
                        assert!(skills.skill(s).is_some(), "{at}: skill {s}")
                    }
                    ObjKind::Ability { ability: Some(a) } if a != "mend" && a != "special" => {
                        assert!(
                            kit.abilities.iter().any(|x| &x.id == a),
                            "{at}: ability {a}"
                        )
                    }
                    ObjKind::Emote { emote, zone: z, .. } => {
                        if let Some(e) = emote {
                            assert!(emotes.contains(&e.as_str()), "{at}: emote {e}");
                        }
                        if let Some(z) = z {
                            assert!(zone(z), "{at}: zone {z}");
                        }
                    }
                    ObjKind::Chest { zone: Some(z) } => assert!(zone(z), "{at}: zone {z}"),
                    ObjKind::Gather { skill, item } => {
                        if let Some(s) = skill {
                            assert!(skills.skill(s).is_some(), "{at}: skill {s}");
                        }
                        if let Some(i) = item {
                            assert!(self::item_ok(*i), "{at}: item {i}");
                        }
                    }
                    ObjKind::Produce { skill: Some(s), .. } => {
                        assert!(skills.skill(s).is_some(), "{at}: skill {s}")
                    }
                    _ => {}
                }
                if let ObjKind::Reach { zone: z, x, y, .. } = &o.kind {
                    let zd = w.zone(z).unwrap();
                    assert!(
                        zd.cell(*x, *y) == crate::logic::zone::Cell::Air
                            && zd.cell(*x, *y + 1) != crate::logic::zone::Cell::Air,
                        "{at}: reach target must be air over a floor"
                    );
                }
            }
            for e in &st.effects {
                effects.push((at.clone(), e));
            }
        }
        let r = &q.rewards;
        for (i, _) in &r.items {
            assert!(item(*i), "quest {}: reward item {i}", q.id);
        }
        if let Some(t) = &r.title {
            assert!(title(t), "quest {}: title {t}", q.id);
        }
        if let Some(d) = &r.dye {
            assert!(dye(d), "quest {}: dye {d}", q.id);
        }
        if let Some(z) = &r.waypoint {
            assert!(waypoint(z), "quest {}: waypoint {z}", q.id);
        }
        for x in &r.xp {
            assert!(
                skills.skill(&x.skill).is_some(),
                "quest {}: skill {}",
                q.id,
                x.skill
            );
        }
    }
    for (id, d) in &cat.dialogues {
        for l in &d.lines {
            for e in l
                .effects
                .iter()
                .chain(l.choices.iter().flat_map(|c| &c.effects))
            {
                effects.push((format!("dialogue {id}"), e));
            }
        }
    }
    for (at, e) in &effects {
        match e {
            Effect::Flag(f) => {
                flags_set.insert(f.clone());
            }
            Effect::Give { item: i, .. } | Effect::Take { item: i, .. } => {
                assert!(item(*i), "{at}: item {i}")
            }
            Effect::Waypoint(z) => assert!(waypoint(z), "{at}: waypoint {z}"),
            Effect::Xp { skill, .. } => assert!(skills.skill(skill).is_some(), "{at}: {skill}"),
            Effect::Title(t) => assert!(title(t), "{at}: title {t}"),
            Effect::Dye(d) => assert!(dye(d), "{at}: dye {d}"),
            Effect::Companion(id) => assert!(
                crate::logic::cosmetic_catalog::key_is_valid(&format!("companion/{id}")),
                "{at}: companion {id}"
            ),
            _ => {}
        }
    }
    for (o, s) in &cat.xp.objective_skill {
        assert!(skills.skill(s).is_some(), "objective_skill {o}: {s}");
    }
    assert!(skills.skill(&cat.xp.met_skill).is_some());
    // Every condition refers to real things; every flag read is set somewhere.
    let mut conds: Vec<(String, &Cond)> = Vec::new();
    for n in cat.npcs.values() {
        for (z, c) in &n.appear {
            assert!(zone(z), "npc {}: appear zone {z}", n.id);
            conds.push((format!("npc {}", n.id), c));
        }
        let barks = n.barks.iter().filter_map(|b| b.when.as_ref());
        for c in (n.dialogue.iter().filter_map(|r| r.when.as_ref())).chain(barks) {
            conds.push((format!("npc {}", n.id), c));
        }
    }
    for q in cat.quests.values() {
        if let Some(c) = &q.available {
            conds.push((format!("quest {}", q.id), c));
        }
    }
    for (id, d) in &cat.dialogues {
        for l in &d.lines {
            for a in &l.alt {
                conds.push((format!("dialogue {id}"), &a.when));
            }
            for c in &l.choices {
                if let Some(c) = &c.when {
                    conds.push((format!("dialogue {id}"), c));
                }
            }
        }
    }
    for (at, c) in conds {
        let mut refs = Vec::new();
        dialogue::cond_refs(c, &mut refs);
        for (kind, r) in refs {
            let ok = match kind {
                "quest" => cat.quests.contains_key(r),
                "skill" => skills.skill(r).is_some(),
                "enemy" => enemies.contains(r),
                "npc" => cat.npcs.contains_key(r),
                "flag" => flags_set.contains(r),
                _ => true,
            };
            assert!(ok, "{at}: unknown {kind} `{r}`");
        }
    }
    // NPC placements: known NPCs; every NPC with a sprite is placed somewhere; stations exist.
    let placed = placements(&w);
    for (z, ids) in &placed {
        for id in ids {
            let n = cat
                .npc(id)
                .unwrap_or_else(|| panic!("{z}: unknown npc {id}"));
            assert!(!n.sprite.is_empty(), "{z}: npc {id} has no sprite");
        }
    }
    for n in cat.npcs.values() {
        if n.station.is_none() {
            assert!(
                placed.values().any(|v| v.contains(&n.id)),
                "npc {} is not placed in any zone",
                n.id
            );
        }
        for z in n.appear.keys() {
            assert!(
                placed.get(z).is_some_and(|v| v.contains(&n.id)),
                "npc {} appears in {z} but isn't placed there",
                n.id
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Playing the content through
// ---------------------------------------------------------------------------------------------

/// Plays quests the way a player would, through dialogue, checking that whoever must be
/// talked to is somewhere the player can reach at that moment.
struct Sim<'a> {
    cat: &'a QuestCatalog,
    world: WorldDef,
    placed: BTreeMap<String, Vec<String>>,
    s: QuestSave,
    w: Mock,
    log: Vec<String>,
}

impl<'a> Sim<'a> {
    fn new(cat: &'a QuestCatalog) -> Self {
        let world = world();
        let placed = placements(&world);
        Sim {
            cat,
            world,
            placed,
            s: QuestSave::default(),
            w: Mock::new(),
            log: Vec::new(),
        }
    }

    /// A zone where `npc` stands right now (stations: the hub).
    fn where_is(&self, npc: &str) -> Option<String> {
        let n = self.cat.npc(npc)?;
        if n.station.is_some() {
            return Some(self.world.start.clone());
        }
        self.placed
            .iter()
            .filter(|(_, v)| v.iter().any(|x| x == npc))
            .map(|(z, _)| z)
            .find(|z| {
                n.appear
                    .get(*z)
                    .is_none_or(|c| self.s.check(self.cat, c, &self.w))
            })
            .cloned()
    }

    fn apply(&mut self, e: &Effect) {
        match e {
            Effect::Start(q) => {
                self.s.start(self.cat, q, &mut self.w);
            }
            Effect::Retry(q) => self.s.retry(self.cat, q),
            Effect::Flag(f) => {
                self.s.flags.insert(f.clone());
            }
            Effect::Unflag(f) => {
                self.s.flags.remove(f);
            }
            Effect::Give { item, n } => *self.w.items.entry(*item).or_default() += u32::from(*n),
            Effect::Take { item, n } => {
                self.w.take_items(*item, u32::from(*n));
            }
            Effect::Coins(c) => self.w.coins += c,
            Effect::SkipOnboarding => {
                self.s.skip_onboarding(self.cat, &mut self.w);
            }
            _ => {}
        }
    }

    /// Talks to `npc` (walking to them first); picks choices by `prefer` (index into the
    /// shown choices, clamped). Returns the dialogue id.
    fn talk(&mut self, npc: &str, prefer: usize) -> String {
        let zone = self
            .where_is(npc)
            .unwrap_or_else(|| panic!("{npc} is nowhere to be found ({:?})", self.s.active));
        self.w.go(&zone);
        self.s.tick(self.cat, 0.1, &mut self.w);
        let id = dialogue::pick(self.cat, &self.s, npc, &self.w)
            .unwrap_or_else(|| panic!("{npc} has nothing to say"));
        let (mut run, fx) = Run::start(self.cat, &id).unwrap();
        for e in &fx {
            self.apply(e);
        }
        loop {
            let v = run.view(self.cat, &self.s, &self.w).unwrap();
            let m = if v.choices.is_empty() {
                run.advance(self.cat)
            } else {
                let (i, _) = v.choices[prefer.min(v.choices.len() - 1)];
                run.choose(self.cat, i)
            };
            for e in &m.effects {
                self.apply(e);
            }
            if m.ended {
                break;
            }
        }
        self.log.push(format!("talked to {npc} ({id})"));
        self.s.on_event(
            self.cat,
            &QuestEvent::Talk {
                npc: npc.to_owned(),
                dialogue: id.clone(),
            },
            &mut self.w,
        );
        self.s.record_talk(npc, self.w.now);
        self.w.now += 10;
        id
    }

    /// Does one objective of quest `q`'s current step.
    fn satisfy(&mut self, q: &str, o: &Objective) {
        let n = o.count;
        let ev = |s: &mut Self, ev: QuestEvent| {
            for _ in 0..n {
                s.s.on_event(s.cat, &ev, &mut s.w);
            }
        };
        match &o.kind {
            ObjKind::Kill {
                kind,
                elite,
                boss,
                zone,
                with_ally,
            } => {
                if let Some(z) = zone {
                    self.w.go(z);
                }
                if *with_ally {
                    self.w.allies = 1;
                }
                let k = kind.clone().unwrap_or_else(|| "shellgrub".into());
                if *boss {
                    self.w.bosses.insert(k.clone());
                }
                ev(
                    self,
                    QuestEvent::Kill {
                        kind: k,
                        elite: *elite,
                        boss: *boss,
                    },
                );
                self.w.allies = 0;
            }
            ObjKind::Enter { zone } | ObjKind::Race { zone, .. } => self.w.go(zone),
            ObjKind::Discover { what, id } => match what {
                DiscoverWhat::Zone => {
                    let all: Vec<String> = self.world.zones.keys().cloned().collect();
                    for z in all.iter().take(n as usize) {
                        self.w.zones.insert(z.clone());
                    }
                }
                DiscoverWhat::Waypoint => {
                    let lit: Vec<String> = self
                        .world
                        .zones
                        .values()
                        .filter(|z| z.waypoint().is_some())
                        .map(|z| z.id.clone())
                        .collect();
                    if let Some(z) = id {
                        self.w.waypoints.insert(z.clone());
                    }
                    for z in lit.iter().take(n as usize) {
                        self.w.waypoints.insert(z.clone());
                    }
                }
                _ => ev(
                    self,
                    QuestEvent::Discover {
                        what: *what,
                        zone: id.clone().unwrap_or_else(|| self.w.zone.clone()),
                    },
                ),
            },
            ObjKind::Reach { zone, x, y, .. } => {
                self.w.go(zone);
                self.w.pos = (*x as f32 + 0.5, *y as f32 + 1.0);
            }
            ObjKind::Collect { item } | ObjKind::Deliver { item, .. } => {
                *self.w.items.entry(*item).or_default() += n;
            }
            ObjKind::Craft => ev(self, QuestEvent::Craft),
            ObjKind::Upgrade => ev(self, QuestEvent::Upgrade),
            ObjKind::Salvage => ev(self, QuestEvent::Salvage),
            ObjKind::Buy => ev(self, QuestEvent::Buy),
            ObjKind::Sell => ev(self, QuestEvent::Sell),
            ObjKind::SkillLevel { skill, level } => {
                self.w.skills.insert(skill.clone(), *level);
            }
            ObjKind::BuyNode { skill } => ev(
                self,
                QuestEvent::BuyNode {
                    skill: skill.clone().unwrap_or_else(|| "stride".into()),
                },
            ),
            ObjKind::Ability { ability } => ev(
                self,
                QuestEvent::Ability {
                    id: ability.clone().unwrap_or_else(|| "cinder_bolt".into()),
                },
            ),
            ObjKind::Revive => ev(self, QuestEvent::Revive),
            ObjKind::Emote { emote, zone, near } => {
                if let Some(z) = zone {
                    self.w.go(z);
                }
                ev(
                    self,
                    QuestEvent::Emote {
                        name: emote.clone().unwrap_or_else(|| "wave".into()),
                        near: near.iter().cloned().collect(),
                    },
                );
            }
            ObjKind::Talk { .. } => {}
            ObjKind::Chest { zone } => {
                if let Some(z) = zone {
                    self.w.go(z);
                }
                ev(self, QuestEvent::Chest);
            }
            ObjKind::Break => ev(self, QuestEvent::Break),
            ObjKind::Action { action } => ev(self, QuestEvent::Action(*action)),
            ObjKind::Flag { flag } => panic!("{q}: flag objective `{flag}` has no player action"),
            ObjKind::Party => self.w.allies = 1,
            ObjKind::Gather { skill, item } => ev(
                self,
                QuestEvent::Gather {
                    skill: skill.clone().unwrap_or_else(|| "delving".into()),
                    item: item.unwrap_or(1101),
                    count: 1,
                },
            ),
            ObjKind::Catch { item } => ev(
                self,
                QuestEvent::Catch {
                    item: item.unwrap_or(1),
                },
            ),
            ObjKind::Produce { skill, recipe } => ev(
                self,
                QuestEvent::Produce {
                    skill: skill.clone().unwrap_or_else(|| "hearthcraft".into()),
                    recipe: recipe.clone().unwrap_or_else(|| "any".into()),
                    count: 1,
                },
            ),
            ObjKind::Feast { with_ally } => ev(
                self,
                QuestEvent::Feast {
                    allies: usize::from(*with_ally),
                },
            ),
            ObjKind::Combo => ev(self, QuestEvent::Combo),
            ObjKind::Trade => ev(self, QuestEvent::Trade),
            ObjKind::Music { what, tune, near } => ev(
                self,
                QuestEvent::Music {
                    what: *what,
                    tune: tune.clone().unwrap_or_default(),
                    near: near.iter().cloned().collect(),
                    count: 1,
                },
            ),
            ObjKind::WorldEvent { kind, with_ally } => ev(
                self,
                QuestEvent::WorldEvent {
                    kind: kind.clone().unwrap_or_else(|| "vigil".into()),
                    allies: *with_ally,
                    done: true,
                },
            ),
        }
        self.s.tick(self.cat, 0.1, &mut self.w);
        self.w.allies = 0;
    }

    /// Plays quest `q` to the end (talks last in each step).
    fn play(&mut self, q: &str, prefer: usize) {
        for _ in 0..40 {
            let Some(p) = self.s.active.get(q).cloned() else {
                assert!(self.s.is_done(q), "{q} neither active nor done");
                return;
            };
            let def = self.cat.quest(q).unwrap();
            let step = &def.steps[p.step];
            for (i, o) in step.objectives.iter().enumerate() {
                let hand_in = matches!(o.kind, ObjKind::Deliver { .. });
                if (!o.is_talk() || hand_in) && p.counts[i] < o.count {
                    self.satisfy(q, o);
                }
            }
            let before = p.step;
            let Some(p) = self.s.active.get(q).cloned() else {
                continue;
            };
            if p.step != before {
                continue;
            }
            let talks: Vec<String> = def.steps[p.step]
                .objectives
                .iter()
                .zip(&p.counts)
                .filter(|(o, c)| o.is_talk() && **c < o.count)
                .filter_map(|(o, _)| o.npc().map(str::to_owned))
                .collect();
            for npc in talks {
                assert!(
                    self.s.turn_in(self.cat, q, &npc, &self.w) || !self.s.is_active(q),
                    "{q} step {}: talking to {npc} would not count",
                    p.step
                );
                let d = self.talk(&npc, prefer);
                // Fresh start effects (like `skip`) may have moved things along.
                if !self.s.is_active(q) {
                    break;
                }
                let _ = d;
            }
        }
        panic!(
            "{q} did not finish: {:?}\n{}",
            self.s.active.get(q),
            self.log.join("\n")
        );
    }
}

#[test]
fn main_chain_plays_through_without_dead_ends() {
    let cat = quests();
    let mut sim = Sim::new(cat);
    sim.s.bootstrap(cat, false, &mut sim.w);
    let mut order = Vec::new();
    for _ in 0..50 {
        let Some(q) = sim
            .s
            .active
            .keys()
            .find(|q| cat.quest(q).is_some_and(QuestDef::is_main))
            .cloned()
        else {
            break;
        };
        order.push(q.clone());
        sim.play(&q, 0);
    }
    let chain: Vec<String> = cat.main_chain().iter().map(|q| q.id.clone()).collect();
    assert_eq!(order, chain, "the main chain runs in order");
    assert!(chain.iter().all(|q| sim.s.is_done(q)));
    for f in [
        "tamsin_rescued",
        "fen_rescued",
        "nell_rescued",
        "lanterns_relit",
    ] {
        assert!(sim.s.flag(f), "{f}");
    }
    for f in [
        "marl_met",
        "knows_sparks",
        "crossing_open",
        "lights_crossed",
        "edda_met",
        "knows_hung",
        "balance_level",
        "keel_even",
        "nan_met",
        "knows_nightlight",
        "shutter_open",
        "morning_comes",
    ] {
        assert!(sim.s.flag(f), "{f}");
    }
    assert_eq!(sim.where_is("dregs").as_deref(), Some("lantern_quay"));
    assert_eq!(sim.where_is("edda").as_deref(), Some("riggers_rest"));
    assert_eq!(sim.where_is("nan").as_deref(), Some("the_landing"));
    // Everyone rescued lives in the hub now.
    for npc in ["tamsin", "fen", "nell", "mott", "farthing", "whisk"] {
        assert_eq!(sim.where_is(npc).as_deref(), Some("hub"), "{npc}");
    }
}

/// "Show me the rack" and then a talk about tonics: the rack comes first, the rest after it.
#[test]
fn the_rack_opens_before_the_rest_of_the_talk() {
    use super::dialogue::shown_first;
    let cat = quests();
    for id in ["wick_first_done", "wick_intro"] {
        let lines = &cat.dialogue(id).unwrap().lines;
        let offers = |l: &Line| l.choices.iter().any(|c| c.say == "Show me the rack.");
        let (mut run, _) = Run::start(cat, id).unwrap();
        run.line = lines.iter().position(offers).unwrap();
        let mut no = run.clone();
        assert!(shown_first(&run.choose(cat, 0)), "{id}");
        let rest = &lines[run.line].say;
        assert!(
            rest.contains("tonics") || rest.contains("Talk to me"),
            "{rest}"
        );
        assert!(run.advance(cat).ended, "{id}: one line is left");
        assert!(!shown_first(&no.choose(cat, 1)), "{id}: declined");
    }
    // (Where nothing is left to say, it opens at the end as ever.)
    let (mut run, _) = Run::start(cat, "wick_moss_hint").unwrap();
    assert!(!shown_first(&run.choose(cat, 0)));
}

#[test]
fn skipping_the_tutorial_through_wick_works() {
    let cat = quests();
    let mut sim = Sim::new(cat);
    sim.s.bootstrap(cat, false, &mut sim.w);
    // Wick's first dialogue: the second choice skips the tutorial.
    sim.talk("wick", 1);
    assert!(!sim.s.onboarding(cat));
    assert!(sim.s.is_active(VETERAN_START));
}

#[test]
fn every_side_quest_is_offered_and_completable() {
    let cat = quests();
    // Finish the story first, then take every side quest from its giver.
    let mut sim = Sim::new(cat);
    sim.s.bootstrap(cat, false, &mut sim.w);
    for q in cat.main_chain() {
        sim.play(&q.id, 0);
    }
    let sides: Vec<&QuestDef> = cat.quests.values().filter(|q| !q.is_main()).collect();
    // Quests whose availability depends on another side quest come after it.
    let mut todo: Vec<&QuestDef> = sides.clone();
    for _ in 0..4 {
        let mut later = Vec::new();
        for q in todo {
            let avail = q
                .available
                .as_ref()
                .is_some_and(|c| sim.s.check(cat, c, &sim.w));
            if !avail {
                later.push(q);
                continue;
            }
            // Offered in the giver's dialogue (a choice / line that starts it).
            let offered = cat
                .dialogues
                .values()
                .filter(|d| d.npc == q.giver)
                .flat_map(|d| &d.lines)
                .flat_map(|l| {
                    l.effects
                        .iter()
                        .chain(l.choices.iter().flat_map(|c| &c.effects))
                })
                .any(|e| *e == Effect::Start(q.id.clone()));
            assert!(offered, "{} is never offered by {}", q.id, q.giver);
            assert!(sim.s.offers(cat, &q.giver, &sim.w).contains(&q.id));
            sim.s.start(cat, &q.id, &mut sim.w);
            sim.play(&q.id, 0);
            assert!(sim.s.is_done(&q.id));
        }
        todo = later;
    }
    assert!(
        todo.is_empty(),
        "never available: {:?}",
        todo.iter().map(|q| &q.id).collect::<Vec<_>>()
    );
}

#[test]
fn choices_change_rewards_and_lines() {
    let cat = quests();
    // Jory: paid vs. friend changes the later reward.
    for (prefer, flag) in [(0usize, "jory_paid"), (1, "jory_friend")] {
        let mut sim = Sim::new(cat);
        sim.s.done.insert("first_light".into());
        sim.s.start(cat, "jorys_pack", &mut sim.w);
        sim.play("jorys_pack", prefer);
        assert!(sim.s.flag(flag), "{flag}");
    }
    // Mott's line at the end depends on whether he got a spark.
    let mut s = QuestSave::default();
    let w = Mock::new();
    s.flags.insert("lanterns_relit".into());
    let (run, _) = Run::start(cat, "mott_greet").unwrap();
    let plain = run.view(cat, &s, &w).unwrap().text;
    // Wick's ledger: asking the lamp's name (or not) changes what he writes at the end.
    for (prefer, flag) in [(0usize, "asked_name"), (1, "left_name")] {
        let mut sim = Sim::new(cat);
        sim.s.flags.insert("marl_met".into());
        sim.s.start(cat, "names_on_the_water", &mut sim.w);
        sim.s.flags.insert("lanterns_relit".into());
        sim.s.flags.insert("tamsin_rescued".into());
        sim.play("names_on_the_water", prefer);
        assert!(sim.s.flag(flag), "{flag}");
    }
    // How Farthing came down, and what you said to Edda: each is remembered in a later line.
    let line = |sim: &Sim, id: &str, at: usize| {
        let l = &cat.dialogues[id].lines[at];
        let hit = l.alt.iter().find(|a| sim.s.check(cat, &a.when, &sim.w));
        hit.map_or(&l.say, |a| &a.say).clone()
    };
    let mut told = BTreeSet::new();
    for (prefer, flags) in [
        (0usize, ["farthing_hand", "owned_tilt"]),
        (1, ["farthing_stone", "stood_by_lights"]),
    ] {
        let mut sim = Sim::new(cat);
        for f in ["edda_met", "tamsin_rescued", "lanterns_relit"] {
            sim.s.flags.insert(f.into());
        }
        for (q, flag) in ["half_a_farthing", "what_holds_it_up"]
            .into_iter()
            .zip(flags)
        {
            sim.s.start(cat, q, &mut sim.w);
            sim.play(q, prefer);
            assert!(sim.s.flag(flag), "{flag}");
        }
        told.insert(line(&sim, "farthing_ready", 1));
        told.insert(line(&sim, "wick_kettle_down", 5));
    }
    assert_eq!(told.len(), 4, "{told:?}");
    s.flags.insert("mott_has_spark".into());
    let spark = run.view(cat, &s, &w).unwrap().text;
    assert_ne!(plain, spark);
}

/// Leaving a talk after a choice and coming back to choose again: only the last answer is kept.
#[test]
fn an_act_six_choice_takes_back_the_other_one() {
    let cat = quests();
    for (id, flags) in [
        ("farthing_meet", ["farthing_hand", "farthing_stone"]),
        ("edda_truth", ["owned_tilt", "stood_by_lights"]),
    ] {
        let mut lines = cat.dialogues[id].lines.iter();
        let choices = &lines.find(|l| l.choices.len() == 2).unwrap().choices;
        for (first, last) in [(0, 1), (1, 0)] {
            let mut sim = Sim::new(cat);
            for c in [first, last] {
                for e in &choices[c].effects {
                    sim.apply(e);
                }
                assert!(sim.s.flag(flags[c]), "{id}: {}", flags[c]);
            }
            assert!(!sim.s.flag(flags[first]), "{id}: {}", flags[first]);
        }
    }
}

/// Act 7's choices: each takes back the other one, and is heard of again later.
#[test]
fn an_act_seven_choice_is_kept_alone_and_heard_of_again() {
    let cat = quests();
    let w = Mock::new();
    for (id, flags) in [
        ("whisk_meet", ["whisk_led", "whisk_sheeted"]),
        ("whisk_note", ["told_waking", "told_living"]),
        ("whisk_note", ["shutter_one", "shutter_two"]),
        ("whisk_ready", ["whisk_carried", "whisk_walked"]),
    ] {
        let sets = |e: &Effect| matches!(e, Effect::Flag(f) if f == flags[0]);
        let mut lines = cat.dialogues[id].lines.iter();
        let choices = &lines
            .find(|l| l.choices.iter().any(|c| c.effects.iter().any(sets)))
            .unwrap()
            .choices;
        assert_eq!(choices.len(), 2, "{id}");
        for (first, last) in [(0, 1), (1, 0)] {
            let mut sim = Sim::new(cat);
            for c in [first, last] {
                choices[c].effects.iter().for_each(|e| sim.apply(e));
                assert!(sim.s.flag(flags[c]), "{id}: {}", flags[c]);
            }
            assert!(!sim.s.flag(flags[first]), "{id}: {}", flags[first]);
        }
    }
    // (The width of the shutter also shows: `nodes/morning.rs`.)
    let hears = |id: &str, flags: &[&str]| {
        let mut s = QuestSave::default();
        s.flags.extend(flags.iter().map(|f| (*f).to_owned()));
        let said = cat.dialogues[id].lines.iter().map(|l| {
            let hit = l.alt.iter().find(|a| s.check(cat, &a.when, &w));
            hit.map_or(&l.say, |a| &a.say).clone()
        });
        said.collect::<Vec<_>>()
    };
    for (id, rest, [a, b]) in [
        ("nan_whisk", &[][..], ["whisk_led", "whisk_sheeted"]),
        ("nan_after", &[], ["told_waking", "told_living"]),
        ("wick_morning", &[], ["shutter_one", "shutter_two"]),
        (
            "whisk_greet",
            &["whisk_home"],
            ["whisk_carried", "whisk_walked"],
        ),
    ] {
        let with = |f: &'static str| hears(id, &[rest, &[f]].concat());
        assert_ne!(with(a), with(b), "{id}");
    }
}

/// Whisk is in one place at a time, at every moment of the story, and so is everybody's talk.
#[test]
fn whisk_is_always_somewhere_and_only_there() {
    let cat = quests();
    let mut sim = Sim::new(cat);
    sim.s.bootstrap(cat, false, &mut sim.w);
    let whisk = &cat.npc("whisk").unwrap().appear;
    let mut seen = BTreeSet::new();
    for q in cat.main_chain() {
        let there = |sim: &Sim| -> Vec<String> {
            let on = |(_, c): &(&String, &Cond)| sim.s.check(cat, c, &sim.w);
            whisk.iter().filter(on).map(|(z, _)| z.clone()).collect()
        };
        let before = there(&sim);
        assert_eq!(before.len(), 1, "{}: {before:?}", q.id);
        seen.extend(before);
        sim.play(&q.id, 0);
        let after = there(&sim);
        assert_eq!(after.len(), 1, "{}: {after:?}", q.id);
        seen.extend(after);
    }
    assert_eq!(seen.len(), 4, "{seen:?}");
}

/// Small talk of act 7: the dust is spoken of while it falls, and the morning once it comes.
#[test]
fn act_seven_small_talk_follows_the_story() {
    let cat = quests();
    let w = Mock::new();
    let first = |s: &QuestSave, id: &str| {
        let (run, _) = Run::start(cat, id).unwrap();
        run.view(cat, s, &w).unwrap().text
    };
    let talks = [
        "wick", "bran", "tamsin", "fen", "nell", "hask", "marl", "mott", "corra", "dregs", "odile",
        "pell", "edda", "farthing",
    ];
    for who in talks {
        let id = format!("{who}_greet");
        let mut s = QuestSave::default();
        for f in ["keel_even", "balance_level", "farthing_home", "edda_met"] {
            s.flags.insert(f.into());
        }
        for n in ["wick", "bran", "odile", "pell", "hask"] {
            s.record_talk(n, w.now);
        }
        let before = first(&s, &id);
        s.flags.insert("dust_fell".into());
        let dusty = first(&s, &id);
        s.flags.insert("shutter_open".into());
        s.flags.insert("morning_comes".into());
        let morning = first(&s, &id);
        assert!(
            before != dusty && dusty != morning && before != morning,
            "{id}"
        );
    }
}

/// Act 6 talks met at odd moments don't contradict the story.
#[test]
fn act_six_talks_fit_the_moment() {
    let cat = quests();
    let w = Mock::new();
    let mut s = QuestSave::default();
    let line = |s: &QuestSave, id: &str, node: Option<&str>| {
        let lines = &cat.dialogues[id].lines;
        let at = lines.iter().position(|l| l.id.as_deref() == node).unwrap();
        let (mut run, _) = Run::start(cat, id).unwrap();
        run.line = at;
        run.view(cat, s, &w).unwrap()
    };
    // Edda, reached before the quest that introduces her: busy, and nothing to ask her yet.
    let stranger = line(&s, "edda_greet", None);
    assert_eq!(stranger.choices.len(), 1, "{:?}", stranger.choices);
    s.flags.insert("edda_met".into());
    let known = line(&s, "edda_greet", None);
    assert_ne!(stranger.text, known.text);
    assert_eq!(known.choices.len(), 5);
    // Fen's offer, before and after everyone has come down.
    let floating = line(&s, "fen_greet", Some("offer_night_bells")).text;
    s.flags.insert("balance_level".into());
    assert_ne!(
        floating,
        line(&s, "fen_greet", Some("offer_night_bells")).text
    );
    // Farthing tells of Bran knocking back only once he has.
    let news = |s: &QuestSave| line(s, "farthing_greet", Some("learned")).text;
    s.flags.insert("farthing_home".into());
    assert!(!news(&s).contains("knock"));
    s.flags.insert("keel_even".into());
    assert!(news(&s).contains("knock"));
}

#[test]
fn objective_text_and_key_tokens() {
    let cat = quests();
    let q = cat.quest("first_light").unwrap();
    let o = &q.steps[1].objectives[1];
    assert_eq!(super::text::objective_line(o, 1), format!("{} 1/2", o.text));
    let filled = super::text::fill_keys("Jump ({jump}) {not a key} {", &|a| format!("[{a}]"));
    assert_eq!(filled, "Jump ([jump]) {not a key} {");
    // Every token in objective texts is a real input action.
    for q in cat.quests.values() {
        for o in q.steps.iter().flat_map(|s| &s.objectives) {
            super::text::fill_keys(&o.text, &|a| {
                assert!(
                    crate::logic::bindings::action_def(a).is_some(),
                    "{}: unknown action token {{{a}}}",
                    q.id
                );
                String::new()
            });
        }
    }
}

/// The first kill quest of the game can be done with what stands on the road: no lever, no rest,
/// no elite. (It wanted a third Shellgrub, an elite behind a gate nobody mentions.)
#[test]
fn the_first_kill_quest_is_on_the_road() {
    use crate::logic::enemy_ai::catalog;
    use crate::logic::zone::ObjKind as Z;
    let world = crate::logic::world::WorldDef::load_dir(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../godot/levels"
    )))
    .unwrap();
    let zone = world.zone("mossgate_walk").unwrap();
    let gates: Vec<(i32, i32)> = zone
        .objects
        .iter()
        .filter(|o| matches!(o.kind, Z::Gate(_)))
        .flat_map(|o| (0..3).map(|d| (o.cell.0, o.cell.1 - d)))
        .collect();
    let open = zone.open_from(zone.exit('2').unwrap().arrival, &gates);
    let near = zone
        .objects
        .iter()
        .filter(
            |o| matches!(&o.kind, Z::Enemy(e) if e.kind == "shellgrub" && !e.elite && !e.summon),
        )
        .filter(|o| open.contains(&o.cell))
        .count() as u32;
    let gated = zone.objects.iter().any(|o| {
        matches!(&o.kind, Z::Enemy(e) if e.kind == "shellgrub") && !open.contains(&o.cell)
    });
    assert!(gated, "the guard behind the gate is shut in");
    let q = quests().quest("moss_and_teeth").unwrap();
    let want = q.steps[0]
        .objectives
        .iter()
        .find(|o| matches!(o.kind, ObjKind::Kill { .. }))
        .unwrap()
        .count;
    assert!(want <= near, "wants {want}, {near} on the road");
    // None of them rolls as an elite, whatever the session.
    let level = crate::logic::balance::balance().zone_level("mossgate_walk");
    assert!(!catalog().elite.rolls_at(level));
}

/// Which foes roll elite differs from session to session: no quest may need a roll to go one way.
/// Every kill objective has foes that stand in every session; one that asks for elites has placed
/// ones; and the tutorial's foes are ordinary ones that never roll.
#[test]
fn no_kill_quest_hangs_on_an_elite_roll() {
    use crate::logic::balance::balance;
    use crate::logic::enemy_ai::{catalog, enemy_def, kind_id};
    use crate::logic::zone::{EnemySpawn, ObjKind as Z};
    let world = crate::logic::world::WorldDef::load_dir(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../godot/levels"
    )))
    .unwrap();
    let spawners: Vec<(&str, &EnemySpawn)> = world
        .zones
        .values()
        .flat_map(|z| z.objects.iter().map(|o| (z.id.as_str(), &o.kind)))
        .filter_map(|(z, k)| match k {
            Z::Enemy(e) if !e.summon => Some((z, e)),
            _ => None,
        })
        .collect();
    // (Some of a kind always come out ordinary, however many play.)
    assert!(catalog().elite.max_chance < 1.0);
    let mut seen = 0;
    for q in quests().quests.values() {
        for o in q.steps.iter().flat_map(|s| &s.objectives) {
            let ObjKind::Kill {
                kind,
                elite,
                boss,
                zone,
                ..
            } = &o.kind
            else {
                continue;
            };
            seen += 1;
            let what = format!("{}: {}", q.id, o.text);
            let prey: Vec<_> = spawners
                .iter()
                .filter(|(z, _)| zone.as_deref().is_none_or(|want| want == *z))
                .filter(|(_, e)| kind.as_ref().is_none_or(|k| *k == e.kind))
                .filter(|(_, e)| !*boss || kind_id(&e.kind).is_some_and(|k| enemy_def(k).is_boss()))
                .collect();
            // (A mini-boss stands in its zone by a line of its own, and wakes again after a rest.)
            let sleeper = world.zones.values().any(|z| {
                let here = zone.as_deref().is_none_or(|want| want == z.id);
                here && z.miniboss.as_ref().map(|m| &m.0) == kind.as_ref() && kind.is_some()
            });
            assert!(!prey.is_empty() || sleeper, "{what}: nothing to defeat");
            if *elite {
                assert!(prey.iter().any(|(_, e)| e.elite), "{what}: needs a roll");
            }
            if q.onboarding {
                let calm = prey
                    .iter()
                    .filter(|(z, e)| !e.elite && !catalog().elite.rolls_at(balance().zone_level(z)))
                    .count() as u32;
                assert!(calm >= o.count, "{what}: {calm} foes that never roll");
            }
        }
    }
    assert!(seen > 20, "{seen}");
}

/// Saves from when the first kill quest wanted three Shellgrubs: two felled are enough now, even
/// with nothing left to change.
#[test]
fn a_lowered_count_lets_old_saves_go_on() {
    let cat = quests();
    for counts in [[1, 2, 0, 0], [1, 2, 1, 1]] {
        let mut w = Mock::new();
        w.zone = "mossgate_walk".into();
        let mut s = QuestSave::default();
        s.start(cat, "moss_and_teeth", &mut w);
        s.active.get_mut("moss_and_teeth").unwrap().counts = counts.to_vec();
        s.tick(cat, 0.25, &mut w);
        assert_eq!(s.active["moss_and_teeth"].step, 1, "{counts:?}");
    }
}

/// "Bring Jory Horn Chips 0/2" stood there with five of them in the bag.
#[test]
fn a_thing_to_bring_says_when_one_has_it() {
    use super::text::step_lines;
    let cat = quests();
    let d = cat.quest("jorys_pack").unwrap();
    let p = QuestProgress::default();
    let line = |bag, stash| step_lines(d, &p, &|_| (bag, stash))[0].0.clone();
    assert!(line(0, 0).ends_with("0/2"), "{}", line(0, 0));
    assert!(line(1, 0).ends_with("0/2 (1 in your bag)"));
    assert!(line(0, 9).ends_with("(9 in your stash)"));
    assert!(line(1, 9).ends_with("(1 in your bag, 9 in your stash)"));
    assert!(line(5, 9).ends_with("(you have them)"));
}

/// Wick says that the places of a quest are marked on the map: every step that sends the player to
/// somebody, to a foe or into a zone has a mark, whatever else it asks for.
#[test]
fn every_step_that_leads_somewhere_is_on_the_map() {
    let (cat, world) = (quests(), world());
    let marks = |q: &QuestSave, w: &Mock| places::zone_marks(cat, q, w, &world);
    for def in cat.quests.values() {
        for step in 0..def.steps.len() {
            // (With the story before it: who stands where depends on that.)
            let mut q = QuestSave::default();
            quest_setup::set(&mut q, cat, &def.id, quest_setup::Want::Active(step)).unwrap();
            q.active.retain(|id, _| *id == def.id);
            let leads = def.steps[step]
                .objectives
                .iter()
                .filter(|o| !o.optional)
                .all(|o| {
                    let foe = matches!(&o.kind, ObjKind::Kill { kind: Some(_), .. });
                    foe || o.npc().is_some() || o.zone().is_some()
                });
            assert!(
                !leads || !marks(&q, &Mock::new()).is_empty(),
                "{} step {step}",
                def.id
            );
        }
    }

    // Corra's shrikes: where one has been, then Corra, once they are gone.
    let (mut q, mut w) = (QuestSave::default(), Mock::new());
    q.active.insert(
        "the_last_warden".into(),
        QuestProgress {
            step: 0,
            counts: vec![1, 0],
            race_left: None,
            failed: false,
        },
    );
    let zones = |q: &QuestSave, w: &Mock| -> Vec<String> {
        marks(q, w).into_iter().map(|(z, _)| z).collect()
    };
    assert_eq!(
        zones(&q, &w),
        ["gale_stair"],
        "somebody who has seen none yet"
    );
    w.zones
        .extend(["gale_stair", "windbreak_gallery", "hub"].map(str::to_owned));
    assert_eq!(zones(&q, &w), ["gale_stair", "windbreak_gallery"]);
    // Foes of a quest one does not follow stay off the map, its people and places do not.
    q.active.insert(
        "grub_cull".into(),
        QuestProgress {
            step: 0,
            counts: vec![0; 3],
            race_left: None,
            failed: false,
        },
    );
    q.tracked = Some("the_last_warden".into());
    assert_eq!(zones(&q, &w), ["gale_stair", "windbreak_gallery"]);

    // Ferry brass is pried out of sunken hulls: where one has seen some, then Dregs.
    let (mut q, mut w) = (QuestSave::default(), Mock::new());
    let hulls = |counts: [u32; 2]| QuestProgress {
        step: 0,
        counts: counts.to_vec(),
        race_left: None,
        failed: false,
    };
    q.active.insert("dregs_salvage".into(), hulls([0, 0]));
    assert_eq!(zones(&q, &w), ["lantern_quay"]);
    w.zones
        .extend(["lantern_quay", "tidelocks", "hub"].map(str::to_owned));
    assert_eq!(zones(&q, &w), ["lantern_quay", "tidelocks"]);
    q.flags.insert("dregs_met".into());
    q.active.insert("dregs_salvage".into(), hulls([4, 0]));
    assert_eq!(zones(&q, &w), ["lantern_quay"]);
}

/// Whoever is asked to wave at the light in the shrine's glow sees one there.
#[test]
fn there_is_a_light_to_wave_at() {
    let def = quests().quest("the_last_crossing").unwrap();
    for (step, d) in def.steps.iter().enumerate() {
        let mut q = QuestSave::default();
        let p = QuestProgress {
            step,
            counts: vec![0; d.objectives.len()],
            race_left: None,
            failed: false,
        };
        q.active.insert(def.id.clone(), p);
        if d.objectives
            .iter()
            .any(|o| matches!(o.kind, ObjKind::Emote { .. }))
        {
            assert!(places::first_light_over(&q), "step {step}");
        }
    }
    assert!(!places::first_light_over(&QuestSave::default()));
}

/// An emote somebody asks for has its key beside it: the wheel is easily forgotten by then.
#[test]
fn emotes_come_with_their_key() {
    for (id, q) in &quests().quests {
        for s in &q.steps {
            let asks = |o: &&Objective| matches!(o.kind, ObjKind::Emote { .. });
            let mut all = s.objectives.iter().filter(asks).peekable();
            if all.peek().is_some() {
                assert!(all.any(|o| o.text.contains("{emote}")), "{id}: {}", s.text);
            }
        }
    }
}

/// "Go west into the Tidelocks": some way into that zone does leave on that side. And what is "near the
/// top" of a zone is.
#[test]
fn directions_in_quests_hold_on_the_map() {
    use crate::logic::zone::Side;
    let world = world();
    let mut told = 0;
    for (id, q) in &quests().quests {
        for o in q.steps.iter().flat_map(|s| &s.objectives) {
            match &o.kind {
                ObjKind::Enter { zone } => {
                    let words: Vec<&str> = o.text.split(|c: char| !c.is_alphabetic()).collect();
                    for (word, side) in [("west", Side::Left), ("east", Side::Right)] {
                        if !words.contains(&word) {
                            continue;
                        }
                        told += 1;
                        let holds = world.zones.values().flat_map(|z| &z.exits);
                        let mut holds = holds.filter(|e| e.target_zone == *zone);
                        assert!(holds.any(|e| e.side == side), "{id}: {}", o.text);
                    }
                }
                ObjKind::Reach { zone, y, .. } => {
                    let height = world.zone(zone).unwrap().height as f32;
                    let text = format!("{} {}", q.summary, o.text).to_lowercase();
                    let at = *y as f32 / height;
                    for (word, holds) in [
                        ("near the top", at < 0.25),
                        ("halfway", (0.35..0.65).contains(&at)),
                    ] {
                        told += usize::from(text.contains(word));
                        assert!(!text.contains(word) || holds, "{id}: {word}, at {at:.2}");
                    }
                }
                _ => {}
            }
        }
    }
    assert!(told >= 6, "{told}");
}

fn felled(kind: &str) -> QuestEvent {
    QuestEvent::Kill {
        kind: kind.into(),
        elite: false,
        boss: false,
    }
}

/// Edda asks for the one glintwing of the Loose Stair, which whoever comes down it has met already.
#[test]
fn a_glintwing_beaten_on_the_way_to_edda_counts() {
    let cat = quests();
    for early in [false, true] {
        let (mut q, mut w) = (QuestSave::default(), Mock::new());
        quest_setup::set(&mut q, cat, "loose_ends", quest_setup::Want::Active(2)).unwrap();
        if early {
            q.on_event(cat, &felled("glintwing"), &mut w);
            // (It lasts through a save.)
            q = serde_json::from_str(&serde_json::to_string(&q).unwrap()).unwrap();
        }
        q.active.clear();
        q.start(cat, "riggers_rest", &mut w);
        let talk = QuestEvent::Talk {
            npc: "edda".into(),
            dialogue: "edda_meet".into(),
        };
        q.on_event(cat, &talk, &mut w);
        let p = &q.active["riggers_rest"];
        assert_eq!((p.step, p.counts[1]), (1, u32::from(early)));
        w.waypoints.insert("riggers_rest".into());
        q.tick(cat, 0.1, &mut w);
        assert_eq!(q.active["riggers_rest"].step, if early { 2 } else { 1 });
    }
    // Long before, nobody had asked.
    let (mut q, mut w) = (QuestSave::default(), Mock::new());
    q.on_event(cat, &felled("glintwing"), &mut w);
    assert!(q.flags.is_empty());
}

/// The Breathing Hall has one piper, and the step asks for one. A save that had beaten one of two goes on.
#[test]
fn one_piper_is_enough_for_the_breathing_hall() {
    let cat = quests();
    let (mut q, mut w) = (QuestSave::default(), Mock::new());
    quest_setup::set(
        &mut q,
        cat,
        "the_breathing_hall",
        quest_setup::Want::Active(1),
    )
    .unwrap();
    let hall = &world().zones["breathing_hall"];
    let pipers = hall
        .enemy_spawns()
        .iter()
        .filter(|(k, _)| k == "hushpiper")
        .count();
    let step = &cat.quest("the_breathing_hall").unwrap().steps[1];
    assert!(pipers as u32 >= step.objectives[1].count, "{pipers}");
    q.active.get_mut("the_breathing_hall").unwrap().counts = vec![1, 1];
    w.zone = "breathing_hall".into();
    q.tick(cat, 0.1, &mut w);
    assert_eq!(q.active["the_breathing_hall"].step, 2);
}

/// A node too good for one's hands turns one away. Dregs, Fen and Nell sent a fighter who never pried or picked
/// anything to nodes of level 48 and 50, and it said so only there.
#[test]
fn what_has_to_be_gathered_names_the_level_it_takes() {
    let prof = crate::logic::prof::data::prof();
    let gives = |n: &&crate::logic::prof::data::NodeDef, item: u16| {
        n.r#yield.is_some_and(|(i, ..)| i == item) || n.catches.iter().any(|c| c.0 == item)
    };
    let mut seen = 0;
    for def in quests().quests.values() {
        for o in def.steps.iter().flat_map(|s| &s.objectives) {
            let (skill, item) = match &o.kind {
                ObjKind::Gather { skill, item } => (skill.as_deref(), *item),
                ObjKind::Catch { item } => (Some("angling"), *item),
                _ => continue,
            };
            let Some(item) = item.filter(|_| !o.optional) else {
                continue;
            };
            let n = prof
                .nodes
                .iter()
                .filter(|n| skill.is_none_or(|s| n.skill == s) && gives(n, item))
                .min_by_key(|n| n.level)
                .unwrap();
            let word = format!("{} {}", n.skill, n.level);
            assert!(o.text.to_lowercase().contains(&word), "{}: {word}", o.text);
            seen += 1;
        }
    }
    assert!(seen > 10);
}

/// With the bell-rope and the supper both ready, one talk handed in both, and Marl never said whose chair it was.
#[test]
fn two_quests_for_one_person_are_handed_in_one_after_the_other() {
    let cat = quests();
    let (mut s, mut w) = (QuestSave::default(), Mock::new());
    w.items.insert(978, 3);
    for (id, counts) in [
        ("bell_ringer", vec![5, 0]),
        ("the_usual_twice", vec![2, 0, 0]),
    ] {
        let p = QuestProgress {
            step: 0,
            counts,
            race_left: None,
            failed: false,
        };
        s.active.insert(id.into(), p);
    }
    for (said, left) in [("marl_bell_done", 1), ("marl_supper_done", 0)] {
        let d = dialogue::pick(cat, &s, "marl", &w).unwrap();
        assert_eq!(d, said);
        let talk = QuestEvent::Talk {
            npc: "marl".into(),
            dialogue: d,
        };
        s.on_event(cat, &talk, &mut w);
        assert_eq!(s.active.len(), left, "after {said}");
    }
}

/// Whoever had a side quest done says so when spoken to again soon after; on a later day they greet as the story has it.
#[test]
fn a_giver_has_a_word_for_the_quest_just_done() {
    let cat = quests();
    let quests = [
        ("jory", "jorys_hot_goods"),
        ("nell", "small_repairs"),
        ("nell", "line_and_sinker"),
        ("marl", "bell_ringer"),
        ("marl", "the_usual_twice"),
        ("dregs", "dregs_salvage"),
        ("dregs", "the_captains_share"),
        ("fen", "salt_and_sleep"),
        ("fen", "night_bells"),
        ("hask", "choir_practice"),
        ("hask", "cut_the_cord"),
        ("edda", "true_vertical"),
        ("edda", "the_assay"),
        ("farthing", "loose_change"),
    ];
    let mut said = BTreeSet::new();
    for (npc, quest) in quests {
        let (mut s, mut w) = (QuestSave::default(), Mock::new());
        w.now = 100_000;
        s.flags
            .extend(["edda_met", "morning_comes"].map(str::to_owned));
        s.record_talk(npc, w.now - 5);
        let line = |s: &QuestSave, w: &Mock| {
            let (run, _) = Run::start(cat, &format!("{npc}_greet")).unwrap();
            run.view(cat, s, w).unwrap().text
        };
        let usual = line(&s, &w);
        s.done.insert(quest.into());
        let now = line(&s, &w);
        assert_ne!(now, usual, "{quest}");
        assert!(said.insert(now), "{quest}");
        w.now += 86_400;
        assert_eq!(line(&s, &w), usual, "{quest}, the day after");
    }
}

/// The four at the stations have something to say in passing in every part of the story, and it fits the strip
/// over their heads. What belongs to one part is not said in another.
#[test]
fn the_keepers_speak_in_passing() {
    let cat = quests();
    let w = Mock::new();
    let mut q = QuestSave::default();
    let said = |q: &QuestSave, id: &str| -> Vec<String> {
        let n = cat.npc(id).unwrap();
        q.barks(cat, n, &w).into_iter().map(str::to_owned).collect()
    };
    for id in ["pell", "bran", "odile", "hask"] {
        assert!(cat.npc(id).unwrap().barks.len() >= 5, "{id}");
        assert!(said(&q, id).len() >= 2, "{id}: always two");
    }
    let has = |q: &QuestSave, id: &str, part: &str| said(q, id).iter().any(|l| l.contains(part));
    assert!(has(&q, "hask", "Grubs lie flat"));
    assert!(!has(&q, "odile", "candle ends"));
    q.done
        .extend(["first_light", "moss_and_teeth", "kindred_flames"].map(str::to_owned));
    assert!(!has(&q, "hask", "Grubs lie flat"));
    assert!(has(&q, "odile", "candle ends") && has(&q, "odile", "key on my hook"));
    assert!(has(&q, "bran", "Wick's rack"));
    for f in [
        "tamsin_rescued",
        "fen_rescued",
        "nell_rescued",
        "lanterns_relit",
    ] {
        q.flags.insert(f.to_owned());
    }
    assert!(has(&q, "pell", "So bright") && !has(&q, "pell", "map lady"));
    for n in cat.npcs.values() {
        for b in &n.barks {
            let lines = crate::logic::social::wrap(&b.say, 28, 3);
            assert!(
                !lines.last().unwrap().ends_with(".."),
                "{}: cut: {}",
                n.id,
                b.say
            );
        }
    }
}
