//! The compendium's bestiary (docs/BESTIARY.md): the list with its filters, a stage beside it, and the
//! open page of one foe, with its moves on a large stage and what is known of it. What a page says is in
//! `logic/bestiary`; this file lays it out and keeps note of whom one meets.

use godot::classes::control::SizeFlags;
use godot::prelude::*;

use super::econ::ui_event;
use super::station::{Act, Entry, Key, Screen};
use super::{Game, Session};
use crate::logic::bestiary::page::{self, Chapter, Reader, Scene, Tone};
use crate::logic::bestiary::{self, FATHOM, Kind, Look, Order, Region, Step};
use crate::logic::enemy_ai::{Archetype, EnemyBrain, Mode, catalog, rare, show};
use crate::nodes::bestiary_stage::{BestiaryStage, Sight};
use crate::nodes::theme;

/// The compendium's tab it is on.
pub(super) const TAB: usize = 7;
/// Seconds between two looks at who is in sight.
const LOOK_EVERY: f32 = 0.4;
/// Half of what a player sees of a zone, less a margin: who is in there has been seen.
const IN_SIGHT: [f32; 2] = [290.0, 150.0];

/// Where the reader is.
#[derive(Debug, Default)]
pub(crate) struct Book {
    look: Look,
    /// Which of its moves is on the stage.
    scene: usize,
    chapter: Chapter,
    look_t: f32,
}

fn color(t: Tone) -> Color {
    match t {
        Tone::Title => theme::COL_ACCENT,
        Tone::Text => theme::text(),
        Tone::Quiet => theme::dim(),
        Tone::Warn => theme::bad(),
        Tone::Good => theme::good(),
    }
}

/// Nothing but a lamp, a gate post, a pillar to whoever walks by: that would be telling.
fn asleep(b: &EnemyBrain) -> bool {
    match b.def.archetype {
        Archetype::Ambusher => b.mode == Mode::Idle,
        Archetype::Champion | Archetype::Boss => b.phase == 0,
        _ => false,
    }
}

impl Game {
    fn book_reader(&self) -> Reader<'_> {
        Reader {
            book: &self.acct().compendium,
            world: self.session.as_ref().map(|s| &*s.zone.world),
            level: crate::logic::dusk::foe_level,
        }
    }

    pub(super) fn is_bestiary(screen: Screen, tab: usize) -> bool {
        screen == Screen::Compendium && tab == TAB
    }

    // -- the list ------------------------------------------------------------------------------

    /// The buttons over the list.
    pub(super) fn bestiary_bar(&self) -> Vec<String> {
        let l = &self.rpg.book.look;
        let kind = match l.kind {
            None => "all",
            Some(Kind::Foe) => "foes",
            Some(Kind::Rare) => "rare foes",
            Some(Kind::Mini) => "mini-bosses",
            Some(Kind::Boss | Kind::Giant) => "bosses",
        };
        vec![
            format!("Region: {}", l.region.map_or("all", Region::name)),
            format!("Kind: {kind}"),
            format!("Order: {}", l.order.name()),
        ]
    }

    /// What the voice adds to them.
    pub(super) fn bestiary_bar_value(&self) -> String {
        let n = self.rpg.book.look.rows(&self.acct().compendium).len();
        format!("shows {n} of {}", bestiary::entries().len())
    }

    pub(super) fn bestiary_bar_press(&mut self, n: usize) {
        let back = crate::nodes::long_list::backwards();
        self.rpg.book.look.press(n, back);
        ui_event("ui_move");
    }

    pub(super) fn bestiary_entries(&self, out: &mut Vec<Entry>) {
        let book = &self.acct().compendium;
        let all = bestiary::entries();
        let rows = self.rpg.book.look.rows(book);
        let by_place = self.rpg.book.look.order == Order::Place;
        let mut region = None;
        for i in rows {
            let e = &all[i];
            if by_place && region != Some(e.region) {
                region = Some(e.region);
                let (done, n) = bestiary::tally(e.region, book);
                out.push(Entry::header(format!(
                    "{}: {done} of {n} beaten",
                    e.region.name()
                )));
            }
            let step = e.step(book);
            let n = e.count(book);
            let name = if step == Step::Rumour {
                e.kind().unmet()
            } else {
                e.name()
            };
            let right = match step {
                Step::Rumour | Step::Seen => step.name().to_lowercase(),
                _ => format!("{}, {n}x", step.name().to_lowercase()),
            };
            let row = Entry::new(Key::Foe(i), name, right);
            out.push(row.color(match step {
                Step::Rumour => theme::dim(),
                Step::Mastered => theme::good(),
                _ => theme::text(),
            }));
        }
    }

    /// Beside the list while nobody is pointed at.
    pub(super) fn bestiary_hint(&self) -> Vec<(String, Color)> {
        let book = &self.acct().compendium;
        let all = bestiary::entries();
        let count = |s: Step| all.iter().filter(|e| e.step(book) >= s).count();
        let (met, beaten) = (count(Step::Seen), count(Step::Beaten));
        vec![
            ("Bestiary".into(), theme::COL_ACCENT),
            (
                format!(
                    "{} pages. Met {met}, beaten {beaten}, mastered {}.",
                    all.len(),
                    count(Step::Mastered)
                ),
                theme::text(),
            ),
            (
                "The more often you beat somebody, the more there is on their page.".into(),
                theme::dim(),
            ),
            (
                "Everybody of a region beaten at least once: a title or a dye (see Milestones)."
                    .into(),
                theme::dim(),
            ),
        ]
    }

    pub(super) fn bestiary_lines(&self, i: usize, open: bool) -> Vec<(String, Color)> {
        let Some(e) = bestiary::entries().get(i) else {
            return Vec::new();
        };
        let (chapter, scene) = if open {
            (self.rpg.book.chapter, self.rpg.book.scene)
        } else {
            (Chapter::About, 0)
        };
        let lines = page::lines(e, chapter, scene, &self.book_reader());
        lines.into_iter().map(|(t, c)| (t, color(c))).collect()
    }

    // -- a page --------------------------------------------------------------------------------

    fn book_scenes(&self, i: usize) -> Vec<Scene> {
        let Some(e) = bestiary::entries().get(i) else {
            return Vec::new();
        };
        page::scenes(e, e.step(&self.acct().compendium))
    }

    /// Who is on the stage: in the list as they stand, on their page in the scene one has turned to.
    fn book_sight(&self, i: usize, open: bool) -> Option<(Region, Sight)> {
        let e = bestiary::entries().get(i)?;
        let step = e.step(&self.acct().compendium);
        let met = step > Step::Rumour;
        let scenes = self.book_scenes(i);
        let scene = scenes.get(if open { self.rpg.book.scene } else { 0 });
        if let Some(d) = scene.and_then(|s| catalog().by_name(s.form?)) {
            let (phase, act) = (1, show::Act::Stand);
            return Some((e.region, Sight::Foe { def: d, phase, act }));
        }
        let sight = match (e.def(), scene) {
            (None, _) => Sight::Fathom { met },
            (Some(d), _) if !met && d.is_boss() => Sight::Nobody,
            (Some(def), None) => Sight::Shape(def),
            (Some(def), Some(s)) => Sight::Foe {
                def,
                phase: s.phase,
                act: s.act.unwrap_or(show::Act::Stand),
            },
        };
        Some((e.region, sight))
    }

    /// The stage for entry `i`, `high` at least.
    pub(super) fn bestiary_stage(
        &self,
        i: Option<usize>,
        open: bool,
        high: f32,
    ) -> Gd<BestiaryStage> {
        let mut st = BestiaryStage::new_alloc();
        st.set_custom_minimum_size(Vector2::new(0.0, high));
        st.set_h_size_flags(SizeFlags::EXPAND_FILL);
        if open {
            st.set_v_size_flags(SizeFlags::EXPAND_FILL);
        }
        match i.and_then(|i| self.book_sight(i, open)) {
            Some((region, sight)) => st.bind_mut().set(region, sight),
            None => st.set_visible(false),
        }
        st
    }

    /// Another one pointed at in the list.
    pub(super) fn bestiary_show(&self, stage: &mut Gd<BestiaryStage>, i: Option<usize>) {
        let sight = i.and_then(|i| self.book_sight(i, false));
        stage.set_visible(sight.is_some());
        if let Some((region, sight)) = sight {
            stage.bind_mut().set(region, sight);
        }
    }

    pub(super) fn bestiary_actions(&self, i: usize) -> Vec<(String, Act)> {
        // (Always the same buttons in the same places: whoever holds one down stays on it.)
        let scenes = self.book_scenes(i);
        let now = scenes.get(self.rpg.book.scene);
        let what = now.map_or("Nothing to see yet".to_owned(), |s| {
            format!("{}/{}  {}", self.rpg.book.scene + 1, scenes.len(), s.name)
        });
        let mut v = vec![
            ("<".to_owned(), Act::BookScene(-1)),
            (format!("{what}  >"), Act::BookScene(1)),
        ];
        v.extend(
            Chapter::ALL
                .iter()
                .enumerate()
                .map(|(n, c)| (c.name().to_owned(), Act::BookRead(n as u8))),
        );
        v.push(("Page back".to_owned(), Act::BookPage(-1)));
        v.push(("Next page".to_owned(), Act::BookPage(1)));
        v.push(("Close the page".to_owned(), Act::Cancel));
        v
    }

    /// What the voice says of them beyond their names.
    pub(super) fn bestiary_value(&self, act: Act) -> Option<String> {
        match act {
            Act::BookScene(1) => Some("next move".to_owned()),
            Act::BookRead(n)
                if Chapter::ALL.get(usize::from(n)) == Some(&self.rpg.book.chapter) =>
            {
                Some("open".to_owned())
            }
            _ => None,
        }
    }

    pub(super) fn bestiary_reading(&self, act: Act) -> bool {
        matches!(act, Act::BookRead(n) if Chapter::ALL.get(usize::from(n)) == Some(&self.rpg.book.chapter))
    }

    /// Whether the open chapter is a list.
    pub(super) fn bestiary_lists(&self) -> bool {
        self.rpg.book.chapter == Chapter::Spoils
    }

    /// A page is opened: from the start.
    pub(super) fn bestiary_open(&mut self) {
        self.rpg.book.scene = 0;
        self.rpg.book.chapter = Chapter::About;
    }

    /// A button of an open page (true: it was one). `at`: its row; the row to turn to comes back.
    pub(super) fn bestiary_act(&mut self, i: usize, act: Act) -> bool {
        let n = self.book_scenes(i).len();
        let book = &mut self.rpg.book;
        match act {
            Act::BookScene(by) => {
                if n > 0 {
                    let to = book.scene as i32 + i32::from(by);
                    book.scene = to.rem_euclid(n as i32) as usize;
                    book.chapter = Chapter::Blows;
                }
            }
            Act::BookRead(c) => {
                let to = Chapter::ALL[usize::from(c).min(Chapter::ALL.len() - 1)];
                book.chapter = to;
                // (The blows are read one by one: from the first.)
                if to == Chapter::Blows && book.scene == 0 {
                    let all = self.book_scenes(i);
                    let first = all.iter().position(|s| !s.answer.is_empty());
                    self.rpg.book.scene = first.unwrap_or(0);
                }
            }
            Act::BookPage(_) => {
                // (The chapter stays: whoever compares spoils goes on comparing them.)
                book.scene = 0;
                if book.chapter == Chapter::Blows {
                    book.chapter = Chapter::About;
                }
            }
            _ => return false,
        }
        ui_event("ui_move");
        true
    }

    /// UI tour: the page of `key`, beaten `wins` times, open at a chapter and a scene.
    pub(super) fn bestiary_tour(&mut self, key: &str, wins: u32, chapter: usize, scene: usize) {
        if let Some((i, e)) = bestiary::of(key) {
            let book = &mut self.account().compendium;
            while e.count(book) < wins {
                book.add_kill(key);
            }
            if self.station_screen() != Some(Screen::Compendium) {
                self.open_station_here(Screen::Compendium);
            }
            self.rpg.book.look = Look::default();
            self.station_set_tab(TAB);
            self.station_open_key(&Key::Foe(i));
        }
        self.rpg.book.chapter = Chapter::ALL[chapter.min(Chapter::ALL.len() - 1)];
        self.rpg.book.scene = scene;
        self.station_rebuild();
    }

    // -- meeting them --------------------------------------------------------------------------

    /// Who is in sight has been met. (Not what hides, or is a stone for now.)
    pub(super) fn bestiary_tick(&mut self, s: &mut Session, dt: f32) {
        self.rpg.book.look_t -= dt;
        if self.rpg.book.look_t > 0.0 {
            return;
        }
        self.rpg.book.look_t = LOOK_EVERY;
        let me = s.player.bind().feet();
        let mut met: Vec<&'static str> = Vec::new();
        for (id, e) in &s.enemies {
            if super::dev::is_dev_enemy(*id) {
                continue;
            }
            let e = e.bind();
            let d = e.feet() - me;
            let b = e.brain();
            if !e.stands()
                || d.x.abs() > IN_SIGHT[0]
                || d.y.abs() > IN_SIGHT[1]
                || b.untouchable()
                || b.hanging()
                || b.summon_only && !e.aggro() && b.mode == Mode::Idle
                || rare::hidden(b)
                || asleep(b)
            {
                continue;
            }
            // (The giant's knots are on its page; that is opened by who has been in the fight.)
            let key = if b.def.is_part() {
                FATHOM
            } else {
                e.kind_key()
            };
            if !met.contains(&key) {
                met.push(key);
            }
        }
        for key in met {
            let before = bestiary::step_of(key, &self.acct().compendium);
            if before == Step::Rumour && self.account().compendium.meet(key) {
                self.book_grew(s, key, before);
                self.econ_mark_dirty();
            }
        }
    }

    /// A page says more now than it did: a line in the feed, no more.
    pub(super) fn book_grew(&mut self, s: &mut Session, kind: &str, before: Step) {
        if let Some(line) = bestiary::grown(kind, before, &self.acct().compendium) {
            godot_print!("[bestiary] {line}");
            s.rpg.hud.push(&line, theme::dim());
        }
    }
}
