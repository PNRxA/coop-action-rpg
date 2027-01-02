//! What is on a page: lines with a tone, chapter by chapter, no more than the player has learnt.

use super::drops::{self, When};
use super::{Entry, Kind, Region, Step, homes};
use crate::logic::compendium::Compendium;
use crate::logic::enemy_ai::defs::RareWay;
use crate::logic::enemy_ai::show::{self, Act};
use crate::logic::enemy_ai::{Archetype, EnemyBrain, EnemyDef, projectile_def};
use crate::logic::items::item_def;
use crate::logic::kit::kit;
use crate::logic::math::V2;
use crate::logic::world::WorldDef;

/// How a line is meant (the page picks the colour).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Title,
    Text,
    Quiet,
    /// What to watch for.
    Warn,
    /// What to do, what one has.
    Good,
}

pub type Line = (String, Tone);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Chapter {
    #[default]
    About,
    Blows,
    Spoils,
    Habits,
}

impl Chapter {
    pub const ALL: [Chapter; 4] = [
        Chapter::About,
        Chapter::Blows,
        Chapter::Spoils,
        Chapter::Habits,
    ];
    pub const fn name(self) -> &'static str {
        match self {
            Chapter::About => "About",
            Chapter::Blows => "Blows",
            Chapter::Spoils => "Spoils",
            Chapter::Habits => "Habits",
        }
    }
}

/// Something to look at on the stage, and what to say of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Scene {
    /// None: it is told, not shown (Old Fathom's hands are larger than any stage).
    pub act: Option<Act>,
    /// Of `EnemyDef::ai.boss.patterns`, from 1.
    pub phase: u8,
    /// The kind on the stage, if it isn't the entry's own.
    pub form: Option<&'static str>,
    pub name: String,
    pub tell: String,
    pub answer: String,
}

fn scene(act: Act, name: &str) -> Scene {
    Scene {
        act: Some(act),
        phase: 1,
        form: None,
        name: name.to_owned(),
        tell: String::new(),
        answer: String::new(),
    }
}

/// What the stage has to show of it at this step, standing first.
pub fn scenes(e: &'static Entry, step: Step) -> Vec<Scene> {
    if step == Step::Rumour {
        return Vec::new();
    }
    let mut out = vec![scene(Act::Stand, "Standing")];
    let told = |key: &str, s: Scene| match e.moves.get(key) {
        Some(w) => Scene {
            name: w.name.clone(),
            tell: w.tell.clone(),
            answer: w.answer.clone(),
            ..s
        },
        None => s,
    };
    let Some(def) = e.def() else {
        if step >= Step::Beaten {
            for w in e.moves.values() {
                out.push(Scene {
                    act: None,
                    name: w.name.clone(),
                    tell: w.tell.clone(),
                    answer: w.answer.clone(),
                    ..scene(Act::Stand, "")
                });
            }
        }
        forms(e, &mut out);
        return out;
    };
    let mut blows = Vec::new();
    for phase in 1..=show::phases(def) {
        for act in show::Show::acts(def, phase) {
            match act {
                Act::Rest if phase == 1 => out.push(scene(Act::Rest, resting(def))),
                Act::Walk if phase == 1 => out.push(told("walk", scene(Act::Walk, "Moving"))),
                Act::Blow(n) if blows.iter().all(|(b, _)| *b != n) => blows.push((n, phase)),
                _ => {}
            }
        }
    }
    // (Seen but not beaten: how it begins. One has lived to tell of that.)
    if step == Step::Seen {
        blows.truncate(1);
    }
    for (n, phase) in blows {
        let s = scene(Act::Blow(n), n.name());
        out.push(Scene {
            phase,
            ..told(n.name(), s)
        });
    }
    if step >= Step::Beaten {
        // A fight that changes its look: how it stands in the end.
        let last = show::phases(def);
        let changes = |p| show::Show::new(def, p, Act::Stand).pose().0;
        if last > 1 && changes(last) != changes(1) {
            out.push(Scene {
                phase: last,
                ..scene(Act::Stand, "At the end of its tether")
            });
        }
        out.push(Scene {
            phase: last,
            ..scene(Act::Fall, "Going down")
        });
        forms(e, &mut out);
    }
    out
}

fn forms(e: &'static Entry, out: &mut Vec<Scene>) {
    for f in &e.forms {
        out.push(Scene {
            form: Some(&f.key),
            tell: f.text.clone(),
            ..scene(Act::Stand, &f.name)
        });
    }
}

fn resting(def: &EnemyDef) -> &'static str {
    match def.archetype {
        Archetype::Rare => "Shut",
        Archetype::Boss => "Waiting",
        _ => "Asleep",
    }
}

/// What a page is written from.
pub struct Reader<'a> {
    pub book: &'a Compendium,
    pub world: Option<&'a WorldDef>,
    /// A zone's level, as dark as the world is now.
    pub level: fn(&str) -> u16,
}

fn times(n: u32) -> String {
    match n {
        1 => "once".to_owned(),
        2 => "twice".to_owned(),
        n => format!("{n} times"),
    }
}

/// "Somewhere", "here" or "here, here and two places you haven't been".
fn places(r: &Reader, key: &str) -> Vec<Line> {
    let Some(world) = r.world else {
        return Vec::new();
    };
    let (known, other): (Vec<_>, Vec<_>) = homes(world, key)
        .into_iter()
        .partition(|z| r.book.zones.contains(z));
    let name = |z: &String| {
        let name = world.zone(z).map_or(z.as_str(), |d| d.name.as_str());
        format!("{name} ({})", (r.level)(z))
    };
    // (Some are at home half the world over.)
    const SOME: usize = 4;
    let mut names: Vec<String> = known.iter().take(SOME).map(name).collect();
    if known.len() > SOME {
        names.push(format!("{} more", known.len() - SOME));
    }
    if names.is_empty() && !other.is_empty() {
        return vec![("Lives somewhere you haven't been.".into(), Tone::Quiet)];
    }
    if !other.is_empty() {
        let n = other.len();
        names.push(format!(
            "{n} place{} you haven't been",
            if n == 1 { "" } else { "s" }
        ));
    }
    if names.is_empty() {
        return Vec::new();
    }
    vec![(format!("Lives in: {}.", names.join(", ")), Tone::Quiet)]
}

/// How far the reader is, and how far it is to the next step.
fn progress(e: &Entry, r: &Reader) -> Line {
    let (n, step) = (e.count(r.book), e.step(r.book));
    let verb = match e.kind() {
        Kind::Rare => "Caught",
        Kind::Giant => "Seen off",
        _ => "Beaten",
    };
    let next = match (step, e.to_go(r.book)) {
        (Step::Seen | Step::Rumour, _) => "Win once, and its blows and spoils are written down.",
        (Step::Beaten, _) => "its habits and the odds",
        (Step::Known, _) => "its numbers and a last word",
        (Step::Mastered, _) => "You know it inside out.",
    };
    let text = match (step, e.to_go(r.book)) {
        (Step::Beaten | Step::Known, Some(1)) => {
            format!("{verb} {}. One more win for {next}.", times(n))
        }
        (Step::Beaten | Step::Known, Some(k)) => {
            format!("{verb} {}. {k} more wins for {next}.", times(n))
        }
        (Step::Mastered, _) => format!("{verb} {}. {next}", times(n)),
        _ => format!("Not beaten yet. {next}"),
    };
    let tone = if step == Step::Mastered {
        Tone::Good
    } else {
        Tone::Quiet
    };
    (text, tone)
}

/// The lines of a chapter. `at`: the scene on the stage ([`scenes`]), for the blows.
pub fn lines(e: &'static Entry, chapter: Chapter, at: usize, r: &Reader) -> Vec<Line> {
    let step = e.step(r.book);
    let mut out: Vec<Line> = Vec::new();
    if step == Step::Rumour {
        out.push((e.kind().unmet().to_owned(), Tone::Title));
        out.push((
            format!("{}, {}", e.kind().name(), e.region.name()),
            Tone::Quiet,
        ));
        out.push((e.rumour(), Tone::Text));
        out.push((
            match e.kind() {
                Kind::Rare => "It stands in for an ordinary foe now and then.",
                Kind::Mini if waits(e) => "It never strikes first. A rest wakes it whole.",
                _ => "Meet it, and there will be more here.",
            }
            .into(),
            Tone::Quiet,
        ));
        return out;
    }
    out.push((e.name().to_owned(), Tone::Title));
    match chapter {
        Chapter::About => about(e, step, r, &mut out),
        Chapter::Blows => blows(e, step, at, &mut out),
        Chapter::Spoils => spoils(e, step, &mut out),
        Chapter::Habits => habits(e, step, r, &mut out),
    }
    out
}

fn about(e: &'static Entry, step: Step, r: &Reader, out: &mut Vec<Line>) {
    out.push((
        format!("{}, {}", e.kind().name(), e.region.name()),
        Tone::Quiet,
    ));
    out.push((e.text.clone(), Tone::Text));
    if step == Step::Mastered {
        out.push((e.margin.clone(), Tone::Good));
    }
    if e.kind() == Kind::Rare {
        let text = format!(
            "Anywhere in the {}, in place of an ordinary foe. A rest may bring one out.",
            e.region.name()
        );
        out.push((text, Tone::Quiet));
    } else if e.region == Region::Landing {
        out.push((
            "Down the Low Line, at the Lowest Landing.".into(),
            Tone::Quiet,
        ));
    } else {
        out.extend(places(r, &e.key));
    }
    out.push(progress(e, r));
}

fn blows(e: &'static Entry, step: Step, at: usize, out: &mut Vec<Line>) {
    let all = scenes(e, step);
    let Some(s) = all.get(at) else { return };
    // (Which one: the heading, with whose page it is.)
    out[0].0 = format!("{}: {}", e.name(), s.name);
    if s.answer.is_empty() {
        // (A form of it: what it is.)
        out.extend((!s.tell.is_empty()).then(|| (s.tell.clone(), Tone::Text)));
    } else {
        // (In words as well as in colour.)
        out.push(("What gives it away".into(), Tone::Quiet));
        out.push((s.tell.clone(), Tone::Warn));
        out.push(("What to do".into(), Tone::Quiet));
        out.push((s.answer.clone(), Tone::Good));
    }
    let secs = match (s.act, e.def()) {
        (Some(Act::Blow(n)), Some(d)) if step == Step::Mastered => {
            Some(show::windup_secs(d, n, s.phase))
        }
        _ => None,
    };
    if let Some(t) = secs {
        out.push((format!("{t:.2} s of warning."), Tone::Quiet));
    }
    if s.phase > 1 && matches!(s.act, Some(Act::Blow(_))) {
        out.push(("It keeps this for later in the fight.".into(), Tone::Quiet));
    }
    if step == Step::Seen {
        out.push(("There is more to it than that.".into(), Tone::Quiet));
    } else if s.tell.is_empty() {
        let blow = |s: &&Scene| !matches!(s.act, Some(Act::Walk)) && !s.answer.is_empty();
        match all.iter().filter(blow).count() {
            0 => out.push((
                "It has no blow. It would rather be gone.".into(),
                Tone::Quiet,
            )),
            1 => out.push(("It has one blow. Go on to it.".into(), Tone::Quiet)),
            n => out.push((format!("It has {n} blows. Go on to them."), Tone::Quiet)),
        }
    }
}

fn spoils(e: &'static Entry, step: Step, out: &mut Vec<Line>) {
    if step < Step::Beaten {
        out.push((
            "Nobody has gone through its pockets yet.".into(),
            Tone::Quiet,
        ));
        return;
    }
    let all = drops::of(e);
    let mut part = |title: &str, want: fn(&When) -> bool| {
        let some: Vec<String> = all
            .iter()
            .filter(|s| want(&s.when))
            .map(|s| match s.when {
                When::Any(p) if step >= Step::Known => {
                    format!("{} ({})", s.what, percent(p))
                }
                When::Any(p) => format!("{} ({})", s.what, drops::odds_word(p)),
                _ => s.what.clone(),
            })
            .collect();
        if !some.is_empty() {
            out.push((title.to_owned(), Tone::Quiet));
            out.extend(some.into_iter().map(|t| (t, Tone::Text)));
        }
    };
    let first = if e.kind() == Kind::Giant {
        "One with the first win of every day:"
    } else {
        "With the first win:"
    };
    part("It carries:", |w| matches!(w, When::Any(_)));
    part(first, |w| matches!(w, When::First(_)));
    part("Named gear, with luck and patience:", |w| *w == When::Named);
    if all.is_empty() {
        out.push(("Nothing. Not even pockets.".into(), Tone::Quiet));
    }
    if e.kind() == Kind::Giant || e.region == Region::Landing {
        return;
    }
    let around: Vec<&str> = drops::around(e)
        .into_iter()
        .filter_map(|d| item_def(d).map(|d| d.name))
        .collect();
    out.push((
        format!(
            "Like everybody in the {}: coins, gear, tonics, {}.",
            e.region.name(),
            around.join(", ").to_lowercase()
        ),
        Tone::Quiet,
    ));
}

fn percent(p: f32) -> String {
    if p >= 99.5 {
        drops::odds_word(p).to_owned()
    } else if p >= 10.0 {
        format!("{p:.0} %")
    } else {
        format!("{p:.1} %")
    }
}

fn habits(e: &'static Entry, step: Step, r: &Reader, out: &mut Vec<Line>) {
    if !e.knack.is_empty() && step >= Step::Beaten {
        out.push((e.knack.clone(), Tone::Good));
    }
    let Some(def) = e.def().or_else(|| {
        let f = e.forms.first()?;
        crate::logic::enemy_ai::catalog().by_name(&f.key)
    }) else {
        return;
    };
    if step < Step::Known {
        let text = "Meet it more often to learn its habits.";
        out.push((text.into(), Tone::Quiet));
        return;
    }
    for t in traits(def) {
        out.push((t, Tone::Text));
    }
    if step < Step::Mastered {
        return;
    }
    out.push(numbers(e, def, r));
}

fn numbers(e: &Entry, def: &'static EnemyDef, r: &Reader) -> Line {
    let mut level = r
        .world
        .and_then(|w| homes(w, &e.key).first().map(|z| (r.level)(z)))
        .unwrap_or(1);
    if def.is_rare() {
        let zones = r.world.into_iter().flat_map(|w| w.zones.values());
        let mine = zones.filter(|z| z.biome.id() == e.region.biome() && !z.start);
        let all = mine.map(|z| (r.level)(&z.id)).filter(|l| *l > 1);
        level = all.min().unwrap_or(1);
    }
    let hp = EnemyBrain::new(def, V2::ZERO, level).max_hp;
    (
        format!("At level {level}, alone: {hp} health."),
        Tone::Quiet,
    )
}

/// A mini-boss that sleeps until it is struck. (The Ferrymaster and the Assayer go for whoever comes in.)
fn waits(e: &Entry) -> bool {
    e.def().is_some_and(|d| d.archetype == Archetype::Champion)
}

/// What the statuses it brings go by in `statuses.json`: itself, or what it throws.
fn sources(def: &EnemyDef) -> Vec<String> {
    let ai = &def.ai;
    // (Everybody has a projectile in the table, whether they throw one or not.)
    let throws = !matches!(
        def.archetype,
        Archetype::Crawler
            | Archetype::Flyer
            | Archetype::Brute
            | Archetype::Dropper
            | Archetype::Guard
            | Archetype::Burrower
            | Archetype::Swarm
            | Archetype::Skimmer
            | Archetype::Ambusher
            | Archetype::Roller
            | Archetype::Bearer
            | Archetype::Blinker
            | Archetype::Splicer
            | Archetype::Drifter
            | Archetype::Douser
            | Archetype::Shroud
            | Archetype::Rebounder
            | Archetype::Champion
            | Archetype::Rare
            | Archetype::Boss
            | Archetype::Part
    );
    let shots = [if throws { ai.projectile } else { 0 }, ai.cloud, ai.lamp];
    let shots = shots.into_iter().filter(|p| *p != 0);
    let mut v: Vec<String> = shots
        .filter_map(|p| projectile_def(p).map(|d| d.key.clone()))
        .collect();
    v.push(def.key.clone());
    v.push(format!("{}_beam", def.key));
    // (What the bosses throw is in their code.)
    if def.is_boss() {
        let more: &[&str] = match ai.boss.style.as_str() {
            "wraith" => &["ember_bolt"],
            "beacon" => &["barnacle"],
            "colossus" => &["orb", "shockwave"],
            _ => &[],
        };
        v.extend(more.iter().map(|s| (*s).to_owned()));
    }
    v
}

/// Its habits and its hide, as its numbers have them.
pub fn traits(def: &EnemyDef) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut say = |t: &str| out.push(t.to_owned());
    match def.archetype {
        Archetype::Guard => say("Turns aside blows from the front while its guard is up."),
        Archetype::Warden => {
            say("Turns aside blows from the front, and from both sides beside its partner.");
        }
        Archetype::Bearer => say("Turns aside blows from behind and above."),
        Archetype::Roller => say("Rolling, it only feels a blow from straight above."),
        Archetype::Burrower => say("Nothing touches it under the floor."),
        Archetype::Dropper => say("Goes back to its ceiling if it loses you."),
        Archetype::Mender => say("Mends others, never its own kind and no boss."),
        _ => {}
    }
    match def.ai.rare.as_ref().map(|r| r.way) {
        Some(RareWay::Flee) => say("Runs along floors and up ledges, and is gone if you dawdle."),
        Some(RareWay::Hide) => say("Shut, it hardly feels a blow. Open, it feels them all."),
        Some(RareWay::Call) => say("Keeps behind whoever comes when it calls."),
        None => {}
    }
    if def.flies() {
        say("Flies.");
    }
    let winds_up = !matches!(
        def.ai.rare.as_ref().map(|r| r.way),
        Some(RareWay::Flee | RareWay::Hide)
    );
    if !winds_up {
    } else if def.poise {
        say("Blows don't put it off what it is doing.");
    } else {
        say("A blow while it winds up stops it.");
    }
    if def.ai.stun_damage_mul > 1.0
        && matches!(
            def.archetype,
            Archetype::Brute
                | Archetype::Roller
                | Archetype::Ambusher
                | Archetype::Leaper
                | Archetype::Blinker
        )
    {
        let pct = ((def.ai.stun_damage_mul - 1.0) * 100.0).round();
        out.push(format!("Lying open, it takes {pct:.0} % more."));
    }
    let (shot, cast) = (def.shot_pct, def.cast_hide());
    if shot < 100 || cast < 100 {
        out.push(if shot == cast {
            format!("Thick hide: shots and spells do {shot} %.")
        } else {
            format!("Thick hide: shots do {shot} %, spells {cast} %.")
        });
    }
    if def.is_boss() {
        let (mut none, mut less) = (Vec::new(), Vec::new());
        for s in &kit().statuses {
            let name = s.name.to_lowercase();
            match s.boss_secs_pct {
                0 => none.push(name),
                p if p < 100 => less.push(format!("{name} {p} % as long")),
                _ => {}
            }
        }
        if !none.is_empty() {
            out.push(format!("Shrugs off {}.", none.join(", ")));
        }
        if !less.is_empty() {
            out.push(format!(
                "Some things don't last on it: {}.",
                less.join(", ")
            ));
        }
    }
    let brings: Vec<String> = kit()
        .enemy_sources
        .iter()
        .filter(|(k, _)| sources(def).contains(k))
        .filter_map(|(_, s)| kit().status_by_id(&s.0).map(|d| d.name.to_lowercase()))
        .fold(Vec::new(), |mut v, n| {
            if !v.contains(&n) {
                v.push(n);
            }
            v
        });
    if !brings.is_empty() {
        out.push(format!("What it deals out may {}.", brings.join(" and ")));
    }
    if def.is_boss() {
        out.push("Waits in its arena again soon after you beat it.".to_owned());
    } else if def.archetype == Archetype::Champion {
        out.push("Asleep until struck, and back after a rest.".to_owned());
    }
    out
}
