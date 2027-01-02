//! The tune book (instruments, sheets, own tunes, who plays here) and Jory's instruments: a list,
//! and beside it what the chosen row is and what can be done with it. Enter does the first of
//! those things, Right goes to the others.

use coop_protocol::PlayerId;
use godot::builtin::Side;
use godot::classes::control::{LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::image::Format;
use godot::classes::text_server::AutowrapMode;
use godot::classes::texture_rect::StretchMode;
use godot::classes::{
    AtlasTexture, Button, ColorRect, Control, HBoxContainer, HSlider, Image, ImageTexture, Input,
    Label, MarginContainer, PanelContainer, ScrollContainer, Texture2D, TextureRect, VBoxContainer,
};
use godot::global::{HorizontalAlignment, VerticalAlignment};
use godot::prelude::*;

use super::coop::hint_line;
use super::{Game, Session};
use crate::logic::audio::{Bus, ev};
use crate::logic::bindings::Device;
use crate::logic::music::beat::TEMPI;
use crate::logic::music::catalog::{self, BuyError, Source, Ware, sources};
use crate::logic::music::tunes::{Tune, tunes};
use crate::logic::music::{Instrument, OwnTune, save};
use crate::logic::quests::QuestEvent;
use crate::nodes::music_hud::clock;
use crate::nodes::{audio, music_fx, prefs, theme, ui};

/// The window, small enough to grow with the UI scale.
const SIZE: Vector2 = Vector2::new(416.0, 232.0);
const LIST_W: f32 = 210.0;
const SIDE_W: f32 = 188.0;
const LIST_H: f32 = 173.0;
/// Cells of `icons.png` after the six instruments.
const ICON_TUNE: usize = 6;
const ICON_OWN: usize = 7;
const ICON_BEAT: usize = 9;
const ICON_RECORD: usize = 12;
const ICON_PLAY: usize = 13;
const ICON_MUTE: usize = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Page {
    #[default]
    Instruments,
    Sheets,
    Own,
    Players,
    /// Jory's pack: a window of its own.
    Shelf,
}

impl Page {
    const BOOK: [Page; 4] = [Page::Instruments, Page::Sheets, Page::Own, Page::Players];
    fn title(self) -> &'static str {
        match self {
            Page::Instruments => "Instruments",
            Page::Sheets => "Sheets",
            Page::Own => "My tunes",
            Page::Players => "Players",
            Page::Shelf => "Jory's instruments",
        }
    }
}

/// What a button does.
#[derive(Debug, Clone)]
enum Do {
    TakeOut(Instrument),
    PlayAlong(&'static Tune),
    Listen(&'static Tune),
    PlayOwn(usize),
    AskGive(usize),
    Give(usize, PlayerId),
    Rename(usize),
    /// `true`: one of the waiting ones.
    AskDrop(usize, bool),
    Drop(usize, bool),
    Keep(usize),
    Record,
    Mute(String, bool),
    Others,
    Pulse,
    Beat(u8),
    Buy(Ware),
    /// Back from a question.
    Never,
}

/// A question the side has open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ask {
    Give(usize),
    Drop(usize, bool),
}

struct Row {
    /// What it stands for, however the rows around it change.
    key: String,
    icon: Option<usize>,
    text: String,
    right: String,
    /// 1 to 3 of three stars, or a price's coin, at the right.
    stars: u8,
    coin: bool,
    /// Not to be had now: dim.
    dim: bool,
    about: String,
    acts: Vec<(String, Do)>,
    /// The volume of the others: a slider instead of a button.
    slider: bool,
}

impl Row {
    fn new(icon: impl Into<Option<usize>>, text: impl Into<String>) -> Self {
        let text = text.into();
        Self {
            key: text.clone(),
            icon: icon.into(),
            text,
            right: String::new(),
            stars: 0,
            coin: false,
            dim: false,
            about: String::new(),
            acts: Vec::new(),
            slider: false,
        }
    }
    fn key(mut self, k: impl Into<String>) -> Self {
        self.key = k.into();
        self
    }
    fn right(mut self, t: impl Into<String>) -> Self {
        self.right = t.into();
        self
    }
    fn stars(mut self, n: u8) -> Self {
        self.stars = n.clamp(1, 3);
        self
    }
    fn about(mut self, t: impl Into<String>) -> Self {
        self.about = t.into();
        self
    }
    fn act(mut self, label: impl Into<String>, d: Do) -> Self {
        self.acts.push((label.into(), d));
        self
    }
    fn dim(mut self) -> Self {
        self.dim = true;
        self
    }
}

pub(super) struct Book {
    root: Gd<Control>,
    page: Page,
    rows: Vec<Row>,
    controls: Vec<Gd<Control>>,
    sel: usize,
    /// Just chosen with the mouse: that click only chooses.
    fresh: bool,
    ask: Option<Ask>,
    about: Gd<Label>,
    side: Gd<VBoxContainer>,
    acts: Vec<(Gd<Button>, Do)>,
    message: Gd<Label>,
    /// Ticks open (the key that opened it is not one to close it).
    age: u32,
    /// What the page was made from besides the save.
    seen: Seen,
}

#[derive(Clone, PartialEq, Default)]
struct Seen {
    epoch: u32,
    here: Vec<(PlayerId, u8)>,
    waiting: usize,
    tempo: u8,
    join: Option<PlayerId>,
}

/// Where the focus goes after a page is made anew.
enum At {
    Row(usize),
    Act(usize, usize),
    /// It was made anew by itself: the row with this key and the action called this. A row that is
    /// gone leaves its neighbour, and never an action.
    Same(usize, String, Option<String>),
}

/// Row and action to go to among `rows`.
fn place(rows: &[Row], at: At) -> (usize, Option<usize>) {
    let last = rows.len().saturating_sub(1);
    match at {
        At::Row(i) => (i.min(last), None),
        At::Act(i, k) => (i.min(last), Some(k)),
        At::Same(was, key, act) => match rows.iter().position(|r| r.key == key) {
            Some(i) => {
                let acts = &rows[i].acts;
                (i, act.and_then(|a| acts.iter().position(|x| x.0 == a)))
            }
            None => (was.min(last), None),
        },
    }
}

impl Book {
    pub fn free(&mut self) {
        if self.root.is_instance_valid() {
            self.root.queue_free();
        }
    }
}

fn icon(i: usize) -> Option<Gd<Texture2D>> {
    let mut t = AtlasTexture::new_gd();
    t.set_atlas(&music_fx::texture("icons")?);
    t.set_region(Rect2::new(
        Vector2::new(i as f32 * 16.0, 0.0),
        Vector2::new(16.0, 16.0),
    ));
    Some(t.upcast())
}

fn small(text: &str, color: Color) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
    l.add_theme_color_override("font_color", color);
    l
}

fn blurb(i: Instrument) -> &'static str {
    match i {
        Instrument::Lute => "Plucked. Every note rings out by itself.",
        Instrument::Whistle => "Breathy and clear. Sounds for as long as you hold a key.",
        Instrument::Fiddle => "Bowed. Sounds for as long as you hold a key.",
        Instrument::Bars => "Struck bars of glowstone. Bright, and each note rings out.",
        Instrument::Bellows => "Reeds and air. Sounds for as long as you hold a key.",
        Instrument::Drum => "Seven strokes, soft, plain or strong. Carries everyone else.",
    }
}

fn level(t: &Tune) -> &'static str {
    match t.level {
        0 | 1 => "Easy",
        2 => "Steady",
        _ => "Lively",
    }
}

/// Three stars, `n` of them lit (the font has none).
fn stars(n: u8) -> Option<Gd<Texture2D>> {
    const STAR: [&str; 7] = [
        "...#...", "...#...", "#######", ".#####.", "..###..", ".##.##.", ".#...#.",
    ];
    let mut img = Image::create_empty(25, 7, false, Format::RGBA8)?;
    for i in 0..3 {
        let c = if i < n {
            theme::COL_ACCENT
        } else {
            theme::COL_IRON_DARK
        };
        for (y, line) in STAR.iter().enumerate() {
            for (x, _) in line.bytes().enumerate().filter(|b| b.1 == b'#') {
                img.set_pixel(i32::from(i) * 9 + x as i32, y as i32, c);
            }
        }
    }
    ImageTexture::create_from_image(&img).map(|t| t.upcast())
}

fn whence(s: &Session, src: Option<&Source>) -> String {
    match src {
        Some(Source::Shelf { price }) => format!("Jory Pocketts sells it for {price} coins."),
        Some(Source::Quest { quest, .. }) => match crate::logic::quests::quests().quest(quest) {
            Some(q) => format!("Comes with the quest \"{}\".", q.name),
            None => "Comes with a quest.".to_owned(),
        },
        Some(Source::Found { zone, .. }) => {
            format!("Lies somewhere in {}.", super::travel::zone_label(s, zone))
        }
        Some(Source::Chart) => "In one of Halfpace's caches: follow a treasure chart.".to_owned(),
        None => "Nobody knows where it is.".to_owned(),
    }
}

/// A name for own tune `i` that none of the others has.
fn next_name(own: &[OwnTune], i: usize) -> Option<String> {
    let was = &own.get(i)?.name;
    let from = (0..110).find(|n| save::suggest_name(*n) == *was);
    (1..=110)
        .map(|k| save::suggest_name(from.unwrap_or(0) + k))
        .find(|n| own.iter().all(|t| t.name != *n))
}

impl Game {
    /// Opens the tune book over the strip.
    pub(super) fn music_open_book(&mut self, s: &mut Session) {
        let page = if s.music.to_join().is_some() {
            Page::Sheets
        } else {
            Page::default()
        };
        self.music_open_page(s, page);
    }

    /// Jory's pack: instruments and sheets for coins.
    pub(super) fn music_open_shelf(&mut self, s: &mut Session) {
        self.music_open_page(s, Page::Shelf);
    }

    pub(super) fn music_open_page(&mut self, s: &mut Session, page: Page) {
        // (The keys are the window's now, not the instrument's.)
        self.music_keys(s, false);
        audio::play(ev::INVENTORY_OPEN);
        godot_print!("[music] book open {page:?}");
        self.music_book_build(s, page, At::Row(0));
    }

    fn music_book_close(&mut self, s: &mut Session) {
        if let Some(mut b) = s.music.book.take() {
            b.free();
            audio::play(ev::INVENTORY_CLOSE);
            godot_print!("[music] book closed");
        }
    }

    fn music_seen(&self, s: &Session) -> Seen {
        Seen {
            epoch: prefs::epoch(),
            here: s
                .remotes
                .keys()
                .map(|id| (*id, s.music.band.others.get(id).map_or(0, |m| m.inst.num())))
                .collect(),
            waiting: self.character.music.waiting.len(),
            tempo: s.music.band.beat.tempo,
            join: s.music.to_join().map(|j| j.0),
        }
    }

    // -- the rows of a page -------------------------------------------------------------------------

    fn music_rows(&self, s: &Session, page: Page) -> Vec<Row> {
        match page {
            Page::Instruments => self.music_rows_instruments(s),
            Page::Sheets => self.music_rows_sheets(s),
            Page::Own => self.music_rows_own(),
            Page::Players => Self::music_rows_players(s),
            Page::Shelf => self.music_rows_shelf(),
        }
    }

    fn music_rows_instruments(&self, s: &Session) -> Vec<Row> {
        let mine = &self.character.music;
        Instrument::ALL
            .into_iter()
            .map(|i| {
                let row = Row::new(i.index(), i.name()).key(i.key());
                if mine.has(i) {
                    let out = s.music.playing() == Some(i);
                    row.right(if out { "in hand" } else { "" })
                        .about(blurb(i))
                        .act(if out { "Play on" } else { "Take out" }, Do::TakeOut(i))
                } else {
                    let from = whence(s, sources().instruments.get(i.key()));
                    row.right("not yet")
                        .about(format!("{} {from}", blurb(i)))
                        .dim()
                }
            })
            .collect()
    }

    fn music_rows_sheets(&self, s: &Session) -> Vec<Row> {
        let mine = &self.character.music;
        let mut rows = Vec::new();
        if let Some((id, t)) = s.music.to_join() {
            let who = s.remote_name(id);
            rows.push(
                Row::new(ICON_PLAY, format!("Join {who}"))
                    .key(format!("join {} {}", id.0, t.id))
                    .about(format!(
                        "{who} plays {} right now. Come in at the next bar: the lane shows you \
                         every note.",
                        t.name
                    ))
                    .act("Join in", Do::PlayAlong(t)),
            );
        }
        let paced = if s.music.band.beat.bpm().is_some() {
            "The shared beat is on: the tune runs with it, and friends can join in."
        } else {
            "No beat is on: the tune waits for each of your notes."
        };
        for t in tunes() {
            let word = level(t);
            if mine.sheets.contains(&t.id) {
                let known = mine.learned.contains(&t.id);
                rows.push(
                    Row::new(ICON_TUNE, t.name.as_str())
                        .key(t.id.as_str())
                        .stars(t.level)
                        .about(format!(
                            "{}\n{word}{}. {paced}",
                            t.line,
                            if known {
                                ", and you have it by heart"
                            } else {
                                ""
                            }
                        ))
                        .act("Play along", Do::PlayAlong(t))
                        .act("Listen", Do::Listen(t)),
                );
            } else {
                rows.push(
                    Row::new(ICON_TUNE, "?")
                        .key(t.id.as_str())
                        .stars(t.level)
                        .about(format!(
                            "A sheet you don't have yet. {}",
                            whence(s, sources().sheets.get(&t.id))
                        ))
                        .dim(),
                );
            }
        }
        rows
    }

    fn music_rows_own(&self) -> Vec<Row> {
        let m = &self.character.music;
        let mut rows = Vec::new();
        for (i, t) in m.waiting.iter().enumerate() {
            let full = m.own.len() >= save::KEEP;
            let row = Row::new(ICON_OWN, t.name.as_str())
                .key(format!("waiting {i} {} {}", t.by, t.name))
                .right("new")
                .about(format!(
                    "{} gives you this tune, {} long.{}",
                    if t.by.is_empty() { "Somebody" } else { &t.by },
                    clock(t.secs()),
                    if full {
                        " Your book is full: drop a tune to keep it."
                    } else {
                        ""
                    }
                ));
            let row = if full {
                row
            } else {
                row.act("Keep", Do::Keep(i))
            };
            rows.push(row.act("Drop", Do::AskDrop(i, true)));
        }
        for (i, t) in m.own.iter().enumerate() {
            let inst = t.inst().map_or("?", Instrument::name);
            rows.push(
                Row::new(ICON_OWN, t.name.as_str())
                    .key(format!("own {i} {}", t.name))
                    .right(clock(t.secs()))
                    .about(format!(
                        "By {}, on the {inst}. {} notes. Everyone near you hears it.",
                        if t.by.is_empty() { "somebody" } else { &t.by },
                        t.presses()
                    ))
                    .act("Play", Do::PlayOwn(i))
                    .act("Give a copy", Do::AskGive(i))
                    .act("Other name", Do::Rename(i))
                    .act("Drop", Do::AskDrop(i, false)),
            );
        }
        let left = save::KEEP.saturating_sub(m.own.len());
        let about = format!(
            "The book closes and what you play is written down, up to {:.0} seconds. Room for \
             {left} more of {}.",
            save::LONGEST,
            save::KEEP
        );
        let row = Row::new(ICON_RECORD, "Record a new one");
        rows.push(if left == 0 {
            row.dim().about(format!(
                "The book holds {} tunes of yours. Drop one first.",
                save::KEEP
            ))
        } else {
            row.about(about).act("Record", Do::Record)
        });
        rows
    }

    fn music_rows_players(s: &Session) -> Vec<Row> {
        let on = |b: bool| if b { "On" } else { "Off" };
        let p = prefs::get().music;
        let tempo = s.music.band.beat.tempo;
        let mut beat = Row::new(ICON_BEAT, "Shared beat")
            .right(match TEMPI.get(usize::from(tempo).wrapping_sub(1)) {
                Some(t) => t.1,
                None => "Off",
            })
            .about("One beat for everyone here. Others hear your notes a bar later, right on it.");
        for (i, (bpm, name)) in TEMPI.iter().enumerate() {
            let n = i as u8 + 1;
            if n != tempo {
                beat = beat.act(format!("{name} ({bpm})"), Do::Beat(n));
            }
        }
        if tempo != 0 {
            beat = beat.act("No beat", Do::Beat(0));
        }
        let mut volume = Row::new(None, "Their volume")
            .about("How loud the instruments of other players are. Also in Settings, Audio.");
        volume.slider = true;
        let mut rows = vec![
            beat,
            Row::new(ICON_BEAT, "Beat pulse")
                .right(on(p.pulse))
                .about("A soft knock on every beat while you play. The lamps show it either way.")
                .act(if p.pulse { "Turn off" } else { "Turn on" }, Do::Pulse),
            Row::new(ICON_MUTE, "Others' instruments")
                .right(on(p.others))
                .about("Hear what other players play at all.")
                .act(if p.others { "Turn off" } else { "Turn on" }, Do::Others),
            volume,
        ];
        for id in s.remotes.keys() {
            let name = s.remote_name(*id);
            let inst = s.music.band.others.get(id).map(|m| m.inst);
            let muted = p.is_muted(&name);
            let what = match inst {
                Some(i) => format!("{name} has the {} out.", i.name()),
                None => format!("{name} holds no instrument."),
            };
            rows.push(
                Row::new(inst.map_or(ICON_PLAY, Instrument::index), name.as_str())
                    .key(format!("player {}", id.0))
                    .right(if muted { "muted" } else { "" })
                    .about(if muted {
                        format!("{what} You don't hear them.")
                    } else {
                        what
                    })
                    .act(if muted { "Hear" } else { "Mute" }, Do::Mute(name, !muted)),
            );
        }
        if s.remotes.is_empty() {
            rows.push(Row::new(None, "Nobody else is here").dim());
        }
        rows
    }

    fn music_rows_shelf(&self) -> Vec<Row> {
        catalog::shelf()
            .into_iter()
            .map(|(w, price)| {
                let (icon, name, about) = match w {
                    Ware::Instrument(i) => (i.index(), i.name().to_owned(), blurb(i).to_owned()),
                    Ware::Sheet(t) => (
                        ICON_TUNE,
                        t.name.clone(),
                        format!("A sheet. {} {}.", t.line, level(t)),
                    ),
                };
                let mut row = Row::new(icon, name);
                if w.owned(&self.character.music) {
                    return row.right("yours").about(about).dim();
                }
                let short = price.saturating_sub(self.character.coins);
                row.coin = true;
                row.right(price.to_string())
                    .about(if short > 0 {
                        format!("{about}\n{price} coins: you are {short} short.")
                    } else {
                        format!("{about}\n{price} coins.")
                    })
                    .act("Buy", Do::Buy(w))
            })
            .collect()
    }

    // -- the window -----------------------------------------------------------------------------------

    fn music_book_build(&mut self, s: &mut Session, page: Page, at: At) {
        let gd = self.to_gd();
        let message = s
            .music
            .book
            .as_ref()
            .map_or(String::new(), |b| b.message.get_text().to_string());
        if let Some(mut b) = s.music.book.take() {
            b.free();
        }
        let mut root = Control::new_alloc();
        root.set_name("TuneBook");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_size(Vector2::new(640.0, 360.0));
        theme::apply(&mut root);
        let mut shade = ColorRect::new_alloc();
        shade.set_color(theme::alpha(theme::COL_SHADE, 0.45));
        shade.set_size(Vector2::new(640.0, 360.0));
        shade.set_mouse_filter(MouseFilter::STOP);
        root.add_child(&shade);
        let mut panel = PanelContainer::new_alloc();
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 3);

        // The open page's tab, or the shelf's name and the purse.
        let mut head = HBoxContainer::new_alloc();
        head.add_theme_constant_override("separation", 3);
        let mut title = Label::new_alloc();
        title.set_text(if page == Page::Shelf {
            page.title()
        } else {
            "Tune book"
        });
        title.add_theme_color_override("font_color", theme::COL_ACCENT);
        title.set_h_size_flags(SizeFlags::EXPAND_FILL);
        head.add_child(&title);
        if page == Page::Shelf {
            let coins = format!("You have {} coins", self.character.coins);
            head.add_child(&small(&coins, theme::COL_COIN));
        } else {
            for p in Page::BOOK {
                let mut b = ui::button(p.title());
                theme::set_tab(&mut b, p == page);
                // (The shoulder buttons and PgUp / PgDn turn the page.)
                b.set_focus_mode(godot::classes::control::FocusMode::NONE);
                b.signals()
                    .pressed()
                    .connect_other(&gd, move |g: &mut Self| g.music_book_turn(p));
                head.add_child(&b);
            }
        }
        col.add_child(&head);

        // (A page just closed may still get the focus it asked for: that is not for this one.)
        let id = root.instance_id();
        let rows = self.music_rows(s, page);
        let mut list = VBoxContainer::new_alloc();
        list.add_theme_constant_override("separation", 1);
        list.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let mut controls: Vec<Gd<Control>> = Vec::new();
        for (i, r) in rows.iter().enumerate() {
            let c = if r.slider {
                Self::music_volume_row(&mut list, r)
            } else {
                let b = Self::music_row_button(r);
                b.signals()
                    .pressed()
                    .connect_other(&gd, move |g: &mut Self| g.music_book_pick(i));
                list.add_child(&b);
                b.upcast()
            };
            c.signals()
                .focus_entered()
                .connect_other(&gd, move |g: &mut Self| g.music_book_select(id, i));
            controls.push(c);
        }
        let mut scroll = ScrollContainer::new_alloc();
        scroll.set_custom_minimum_size(Vector2::new(LIST_W, LIST_H));
        scroll.set_horizontal_scroll_mode(godot::classes::scroll_container::ScrollMode::DISABLED);
        scroll.set_follow_focus(true);
        scroll.add_child(&list);

        let mut body = HBoxContainer::new_alloc();
        body.add_theme_constant_override("separation", 6);
        body.add_child(&scroll);
        let mut inset = PanelContainer::new_alloc();
        inset.set_theme_type_variation("InsetPanel");
        inset.set_custom_minimum_size(Vector2::new(SIDE_W, LIST_H));
        inset.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let mut side_scroll = ScrollContainer::new_alloc();
        side_scroll
            .set_horizontal_scroll_mode(godot::classes::scroll_container::ScrollMode::DISABLED);
        side_scroll.set_follow_focus(true);
        let mut side_col = VBoxContainer::new_alloc();
        side_col.add_theme_constant_override("separation", 6);
        side_col.set_h_size_flags(SizeFlags::EXPAND_FILL);
        let mut about = Label::new_alloc();
        theme::body_text(&mut about);
        about.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        about.set_autowrap_mode(AutowrapMode::WORD_SMART);
        about.set_custom_minimum_size(Vector2::new(SIDE_W - 14.0, 0.0));
        side_col.add_child(&about);
        let mut side = VBoxContainer::new_alloc();
        side.add_theme_constant_override("separation", 2);
        // (Room for the focus ring, which the scrolling box would cut.)
        let mut room = MarginContainer::new_alloc();
        for m in ["margin_left", "margin_right", "margin_bottom"] {
            room.add_theme_constant_override(m, 4);
        }
        room.add_child(&side);
        side_col.add_child(&room);
        side_scroll.add_child(&side_col);
        inset.add_child(&side_scroll);
        body.add_child(&inset);
        col.add_child(&body);

        let note = small(&message, theme::COL_ACCENT);
        col.add_child(&note);
        col.add_child(&small(&Self::music_book_hint(page), theme::COL_DIM));
        panel.add_child(&col);
        panel.set_custom_minimum_size(SIZE);
        let corner = (Vector2::new(640.0, 360.0) - SIZE) / 2.0;
        panel.set_position(corner.floor());
        root.add_child(&panel);
        s.music.layer().add_child(&root);

        let (sel, act) = place(&rows, at);
        s.music.book = Some(Book {
            root,
            page,
            rows,
            controls,
            sel,
            fresh: false,
            ask: None,
            about,
            side,
            acts: Vec::new(),
            message: note,
            age: 0,
            seen: self.music_seen(s),
        });
        self.music_book_side(s, act);
        if let Some(b) = &mut s.music.book
            && act.is_none()
            && let Some(c) = b.controls.get(sel)
        {
            c.clone().call_deferred("grab_focus", &[]);
        }
    }

    fn music_book_hint(page: Page) -> String {
        let pad = prefs::prompt_device() == Device::Gamepad;
        let mut t = hint_line(&[("updown", "choose"), ("confirm", "select")]);
        t += if pad {
            "  (D-pad R) more"
        } else {
            "  [Right] more"
        };
        if page != Page::Shelf {
            t += if pad {
                "  (LB)/(RB) page"
            } else {
                "  [PgUp/PgDn] page"
            };
        }
        // (On a gamepad the book's own button turns the page here.)
        let close = if pad || page == Page::Shelf {
            hint_line(&[("back", "close")])
        } else {
            hint_line(&[("music_book", "close")])
        };
        format!("{t}  {close}")
    }

    fn music_row_button(r: &Row) -> Gd<Button> {
        let mut b = ui::button(&r.text);
        theme::set_row(&mut b, false);
        b.set_text_alignment(HorizontalAlignment::LEFT);
        b.set_h_size_flags(SizeFlags::EXPAND_FILL);
        b.set_custom_minimum_size(Vector2::new(0.0, 18.0));
        b.add_theme_font_size_override("font_size", theme::FONT_SMALL);
        if let Some(t) = r.icon.and_then(icon) {
            b.set_button_icon(&t);
        }
        if r.dim {
            for k in ["font_color", "font_hover_color", "font_focus_color"] {
                b.add_theme_color_override(k, theme::dim());
            }
            for k in ["icon_normal_color", "icon_hover_color", "icon_focus_color"] {
                b.add_theme_color_override(k, Color::from_rgba(0.5, 0.5, 0.6, 0.8));
            }
        }
        let picture = if r.coin {
            theme::hud_icon("coin")
        } else if r.stars > 0 {
            stars(r.stars)
        } else {
            None
        };
        if let Some(t) = &picture {
            let mut p = TextureRect::new_alloc();
            p.set_texture(t);
            p.set_stretch_mode(StretchMode::KEEP_CENTERED);
            p.set_anchors_preset(LayoutPreset::RIGHT_WIDE);
            p.set_offset(Side::LEFT, -5.0 - t.get_size().x);
            p.set_offset(Side::RIGHT, -5.0);
            p.set_mouse_filter(MouseFilter::IGNORE);
            b.add_child(&p);
        }
        if !r.right.is_empty() {
            let mut l = small(&r.right, theme::COL_DIM);
            l.set_anchors_preset(LayoutPreset::FULL_RECT);
            let past = picture.map_or(0.0, |t| t.get_size().x + 2.0);
            l.set_offset(Side::RIGHT, -5.0 - past);
            l.set_horizontal_alignment(HorizontalAlignment::RIGHT);
            l.set_vertical_alignment(VerticalAlignment::CENTER);
            l.set_mouse_filter(MouseFilter::IGNORE);
            b.add_child(&l);
        }
        // For the voice: the stars and the coin are pictures, "?" is a sheet not found yet.
        let mut said = if r.text == "?" {
            "A sheet you don't have yet".to_owned()
        } else {
            r.text.clone()
        };
        if r.stars > 0 {
            said.push_str(&format!(", level {}", r.stars));
        }
        if !r.right.is_empty() {
            said.push_str(&format!(", {}", r.right));
            if r.coin {
                said.push_str(" coins");
            }
        }
        crate::nodes::speech::name(&mut b, &said);
        b
    }

    fn music_volume_row(list: &mut Gd<VBoxContainer>, r: &Row) -> Gd<Control> {
        let mut h = HBoxContainer::new_alloc();
        h.add_theme_constant_override("separation", 5);
        h.set_custom_minimum_size(Vector2::new(0.0, 18.0));
        let mut name = small(&format!(" {}", r.text), theme::COL_TEXT);
        name.set_custom_minimum_size(Vector2::new(78.0, 0.0));
        h.add_child(&name);
        let v = f64::from(audio::volumes().get(Bus::Players));
        let mut slider = HSlider::new_alloc();
        slider.set_max(1.0);
        slider.set_step(0.05);
        slider.set_value(v);
        slider.set_custom_minimum_size(Vector2::new(80.0, 12.0));
        slider.set_h_size_flags(SizeFlags::EXPAND_FILL);
        slider.set_v_size_flags(SizeFlags::SHRINK_CENTER);
        crate::nodes::speech::name(&mut slider, &r.text);
        let mut pct = small(&format!("{:.0}%", v * 100.0), theme::COL_DIM);
        pct.set_custom_minimum_size(Vector2::new(28.0, 0.0));
        pct.set_horizontal_alignment(HorizontalAlignment::RIGHT);
        let mut shown = pct.clone();
        slider.signals().value_changed().connect(move |v: f64| {
            shown.set_text(&format!("{:.0}%", v * 100.0));
            audio::set_volume(Bus::Players, v as f32);
        });
        theme::show_focus(&slider);
        h.add_child(&slider);
        h.add_child(&pct);
        list.add_child(&h);
        slider.upcast()
    }

    /// What the chosen row is and what can be done with it. `focus`: the action to go to.
    fn music_book_side(&mut self, s: &mut Session, focus: Option<usize>) {
        let gd = self.to_gd();
        let people: Vec<(PlayerId, String)> = s
            .remotes
            .keys()
            .map(|id| (*id, s.remote_name(*id)))
            .collect();
        let Some(w) = &mut s.music.book else { return };
        for (i, c) in w.controls.iter().enumerate() {
            if let Ok(mut b) = c.clone().try_cast::<Button>() {
                theme::set_row(&mut b, i == w.sel);
            }
        }
        for (b, _) in w.acts.drain(..) {
            b.clone().queue_free();
        }
        let Some(row) = w.rows.get(w.sel) else { return };
        let (text, acts) = match w.ask {
            Some(Ask::Give(_)) if people.is_empty() => (
                "Nobody else is here to give it to.".to_owned(),
                vec![("Back".to_owned(), Do::Never)],
            ),
            Some(Ask::Give(i)) => {
                let mut v: Vec<(String, Do)> = people
                    .into_iter()
                    .map(|(id, name)| (name, Do::Give(i, id)))
                    .collect();
                v.push(("Back".to_owned(), Do::Never));
                ("Who gets a copy? You keep yours.".to_owned(), v)
            }
            Some(Ask::Drop(i, waiting)) => (
                format!("Drop {} for good?", row.text),
                vec![
                    ("No, keep it".to_owned(), Do::Never),
                    ("Yes, drop it".to_owned(), Do::Drop(i, waiting)),
                ],
            ),
            None => (row.about.clone(), row.acts.clone()),
        };
        w.about.set_text(&text);
        let from = w.controls.get(w.sel).cloned();
        for (label, act) in acts {
            let k = w.acts.len();
            let mut b = ui::button(&label);
            b.add_theme_font_size_override("font_size", theme::FONT_SMALL);
            b.set_h_size_flags(SizeFlags::EXPAND_FILL);
            if matches!(act, Do::Drop(..)) {
                b.add_theme_color_override("font_color", theme::bad());
            }
            b.signals()
                .pressed()
                .connect_other(&gd, move |g: &mut Self| g.music_book_act(k));
            w.side.add_child(&b);
            // Left goes back to the row it belongs to.
            if let Some(c) = &from {
                let path = b.get_path_to(c);
                b.set_focus_neighbor(Side::LEFT, &path);
                b.set_focus_neighbor(Side::RIGHT, ".");
            }
            w.acts.push((b, act));
        }
        for c in &mut w.controls {
            // (Not to the tabs nor somewhere by chance.)
            let path = w
                .acts
                .first()
                .map_or_else(|| ".".into(), |(b, _)| c.get_path_to(b));
            c.set_focus_neighbor(Side::RIGHT, &path);
            c.set_focus_neighbor(Side::LEFT, ".");
        }
        if let Some(k) = focus {
            let k = k.min(w.acts.len().saturating_sub(1));
            let to = w.acts.get(k).map(|a| a.0.clone().upcast()).or(from);
            if let Some(mut c) = to {
                c.call_deferred("grab_focus", &[]);
            }
        }
    }

    // -- choosing ---------------------------------------------------------------------------------------

    fn music_book_turn(&mut self, page: Page) {
        if let Some(mut s) = self.session.take() {
            Self::music_book_say(&mut s, "");
            self.music_book_build(&mut s, page, At::Row(0));
            self.session = Some(s);
        }
    }

    fn music_book_select(&mut self, id: InstanceId, i: usize) {
        let Some(mut s) = self.session.take() else {
            return;
        };
        let mut other = false;
        if let Some(w) = &mut s.music.book
            && w.root.instance_id() == id
        {
            other = w.sel != i || w.ask.is_some();
            let mouse = godot::global::MouseButton::LEFT;
            w.fresh = w.sel != i && Input::singleton().is_mouse_button_pressed(mouse);
            w.sel = i;
            if other {
                w.ask = None;
                w.message.set_text("");
            }
        }
        if other {
            self.music_book_side(&mut s, None);
        }
        self.session = Some(s);
    }

    /// Row `i` pressed: the first thing that can be done with it. A mouse click on another row
    /// only chooses it.
    fn music_book_pick(&mut self, i: usize) {
        let Some(mut s) = self.session.take() else {
            return;
        };
        if let Some(w) = &mut s.music.book {
            let clicked = !Input::singleton().is_action_pressed("ui_accept");
            let chosen = std::mem::take(&mut w.fresh) && clicked;
            let act = w.rows.get(i).and_then(|r| r.acts.first()).map(|a| &a.1);
            match act.cloned() {
                _ if chosen => {}
                Some(d) => self.music_book_do(&mut s, d),
                None => audio::play(ev::UI_LOCKED),
            }
        }
        self.session = Some(s);
    }

    fn music_book_act(&mut self, k: usize) {
        let Some(mut s) = self.session.take() else {
            return;
        };
        let act = s.music.book.as_ref().and_then(|w| w.acts.get(k));
        if let Some(d) = act.map(|a| a.1.clone()) {
            self.music_book_do(&mut s, d);
        }
        self.session = Some(s);
    }

    fn music_book_say(s: &mut Session, text: &str) {
        if let Some(w) = &mut s.music.book {
            w.message.set_text(text);
        }
    }

    fn music_book_do(&mut self, s: &mut Session, d: Do) {
        let Some((page, sel)) = s.music.book.as_ref().map(|w| (w.page, w.sel)) else {
            return;
        };
        let ask = |s: &mut Session, a: Option<Ask>| {
            if let Some(w) = &mut s.music.book {
                w.ask = a;
            }
        };
        // The focus stays where it is: on the row, or on the action.
        let on = s
            .music
            .book
            .as_ref()
            .and_then(|w| w.acts.iter().position(|a| a.0.has_focus()));
        let mut again = on.map_or(At::Row(sel), |k| At::Act(sel, k));
        match d {
            Do::TakeOut(i) => {
                self.music_book_close(s);
                if s.music.playing() != Some(i) {
                    self.music_take_out(s, i);
                }
                return;
            }
            Do::PlayAlong(t) => {
                self.music_book_close(s);
                self.music_start_tune(s, t);
                return;
            }
            Do::Listen(t) => {
                if s.music.playing_back() {
                    self.music_stop_playback(s);
                    Self::music_book_say(s, "");
                } else {
                    self.music_listen(s, t);
                    let text = format!("Plays {} for you (press again to stop)", t.name);
                    Self::music_book_say(s, &text);
                }
                return;
            }
            Do::PlayOwn(i) => {
                if let Some(t) = self.character.music.own.get(i).cloned() {
                    self.music_book_close(s);
                    self.music_play_own(s, &t);
                }
                return;
            }
            Do::Record => {
                self.music_book_close(s);
                if s.music.recording().is_none() {
                    self.music_toggle_record(s);
                }
                return;
            }
            Do::AskGive(i) => {
                ask(s, Some(Ask::Give(i)));
                self.music_book_side(s, Some(0));
                return;
            }
            Do::AskDrop(i, waiting) => {
                ask(s, Some(Ask::Drop(i, waiting)));
                self.music_book_side(s, Some(0));
                return;
            }
            Do::Never => {
                ask(s, None);
                self.music_book_side(s, Some(0));
                return;
            }
            Do::Give(i, to) => {
                ask(s, None);
                if !s.remotes.contains_key(&to) {
                    audio::play(ev::UI_LOCKED);
                    Self::music_book_say(s, "They have left");
                    self.music_book_build(s, page, At::Row(sel));
                    return;
                }
                let name = s.remote_name(to);
                self.music_give(s, i, to);
                self.music_book_side(s, Some(1));
                // (Their book may be full: they are told.)
                Self::music_book_say(s, &format!("Sent to {name}"));
                return;
            }
            Do::Rename(i) => {
                if let Some(n) = next_name(&self.character.music.own, i) {
                    self.character.music.own[i].name = n;
                    self.save_character_soon();
                }
            }
            Do::Drop(i, waiting) => {
                let m = &mut self.character.music;
                let from = if waiting { &mut m.waiting } else { &mut m.own };
                if i < from.len() {
                    let t = from.remove(i);
                    godot_print!("[music] dropped '{}'", t.name);
                    Self::music_book_say(s, &format!("{} is gone", t.name));
                }
                self.save_character_soon();
                again = At::Row(sel);
            }
            Do::Keep(i) => {
                if self.character.music.accept(i) {
                    audio::play(ev::ITEM);
                    Self::music_book_say(s, "Kept in your tune book");
                    self.save_character_soon();
                }
                again = At::Row(sel);
            }
            Do::Mute(name, on) => prefs::update(|p| p.music.set_muted(&name, on)),
            Do::Others => prefs::update(|p| p.music.others = !p.music.others),
            Do::Pulse => prefs::update(|p| p.music.pulse = !p.music.pulse),
            Do::Beat(t) => {
                self.music_set_beat(s, t);
                again = At::Row(sel);
            }
            Do::Buy(w) => {
                let paid = catalog::buy(w, &mut self.character.music, &mut self.character.coins);
                let text = match paid {
                    Ok(price) => {
                        audio::play(ev::COIN);
                        s.quests.push(QuestEvent::Buy);
                        self.save_character_soon();
                        let name = match w {
                            Ware::Instrument(i) => i.name(),
                            Ware::Sheet(t) => &t.name,
                        };
                        godot_print!("[music] bought {name} for {price}");
                        again = At::Row(sel);
                        match w {
                            Ware::Instrument(_) => format!(
                                "{name} is yours: {} takes it out",
                                prefs::key_label("instrument")
                            ),
                            Ware::Sheet(_) => format!("{name} is in your tune book"),
                        }
                    }
                    Err(e) => {
                        audio::play(ev::UI_LOCKED);
                        match e {
                            BuyError::Short(n) => format!("{n} coins short"),
                            BuyError::Owned => "You have it already".to_owned(),
                            BuyError::NotForSale => "Not for sale".to_owned(),
                        }
                    }
                };
                Self::music_book_say(s, &text);
                if paid.is_err() {
                    return;
                }
            }
        }
        self.music_book_build(s, page, again);
    }

    // -- every tick --------------------------------------------------------------------------------------

    pub(super) fn music_book_tick(&mut self, s: &mut Session, dt: f32) {
        let _ = dt;
        let seen = s.music.book.is_some().then(|| self.music_seen(s));
        let Some(w) = &mut s.music.book else { return };
        w.age += 1;
        if !s.player.bind().alive() {
            self.music_book_close(s);
            return;
        }
        let (page, sel, asking) = (w.page, w.sel, w.ask.is_some());
        let i = Input::singleton();
        let just = |a: &str| i.is_action_just_pressed(a);
        let turn = i32::from(just("ui_tab_next")) - i32::from(just("ui_tab_prev"));
        if w.age > 1 {
            let back = just("menu") || just("ui_cancel") || just("dash");
            if back && asking {
                w.ask = None;
                self.music_book_side(s, Some(0));
                audio::play(ev::UI_CANCEL);
                return;
            }
            // (A gamepad's button for the book turns its pages.)
            if back || page != Page::Shelf && turn == 0 && just("music_book") {
                self.music_book_close(s);
                return;
            }
            if turn != 0 && page != Page::Shelf {
                let n = Page::BOOK.len() as i32;
                let at = Page::BOOK.iter().position(|p| *p == page).unwrap_or(0) as i32;
                audio::play(ev::UI_MOVE);
                Self::music_book_say(s, "");
                let to = Page::BOOK[(at + turn).rem_euclid(n) as usize];
                self.music_book_build(s, to, At::Row(0));
                return;
            }
            // Jump / Slash press the focused button too (Enter / A do it themselves).
            if (just("jump") || just("attack")) && !just("ui_accept") {
                let focused = w
                    .acts
                    .iter()
                    .map(|a| a.0.clone())
                    .chain(
                        w.controls
                            .iter()
                            .filter_map(|c| c.clone().try_cast::<Button>().ok()),
                    )
                    .find(|b| b.has_focus());
                w.fresh = false;
                if let Some(mut b) = focused {
                    // Deferred: the handler needs the game, which is busy with this tick.
                    // (And the page stays as it is until then.)
                    b.call_deferred("emit_signal", &["pressed".to_variant()]);
                    return;
                }
            }
        }
        // Somebody came, left, began to play or gave a tune; other prompts.
        let Some(seen) = seen.filter(|n| *n != w.seen) else {
            return;
        };
        let focused = w.acts.iter().find(|a| a.0.has_focus());
        match w.ask {
            // Who can get a copy: the same player stays chosen, else "Back" is.
            Some(Ask::Give(_)) if seen.here != w.seen.here => {
                let to = focused.and_then(|a| match &a.1 {
                    Do::Give(_, id) => Some(*id),
                    _ => None,
                });
                let ids: Vec<PlayerId> = seen.here.iter().map(|h| h.0).collect();
                let k = to.and_then(|id| ids.iter().position(|x| *x == id));
                w.seen.here = seen.here;
                self.music_book_side(s, Some(k.unwrap_or(ids.len())));
            }
            Some(_) => {}
            None => {
                let act = focused.map(|a| a.0.get_text().to_string());
                let key = w.rows.get(sel).map(|r| r.key.clone()).unwrap_or_default();
                self.music_book_build(s, page, At::Same(sel, key, act));
            }
        }
    }

    // -- the UI tour ------------------------------------------------------------------------------------

    /// Page `page` with row `row` chosen (`give`: asking who gets a copy of the first tune).
    pub(super) fn music_book_tour(&mut self, s: &mut Session, page: Page, row: usize, give: bool) {
        self.music_open_page(s, page);
        let at = if give { At::Act(row, 1) } else { At::Row(row) };
        self.music_book_build(s, page, at);
        if give {
            self.music_book_do(s, Do::AskGive(0));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_made_anew_keeps_its_row() {
        let row = |k: &str| {
            Row::new(None, "Slow Drip")
                .key(k)
                .act("Play", Do::Never)
                .act("Drop", Do::Never)
        };
        let same = |k: &str, a: &str| At::Same(1, k.into(), Some(a.into()));
        // A gift came in on top.
        let rows = [row("waiting 0"), row("own 0"), row("own 1")];
        assert_eq!(place(&rows, same("own 1", "Drop")), (2, Some(1)));
        // The action is no longer offered, the row is gone, the last row is gone.
        assert_eq!(place(&rows, same("own 0", "Mute")), (1, None));
        assert_eq!(place(&rows, same("own 7", "Drop")), (1, None));
        assert_eq!(place(&rows[..1], same("own 0", "Drop")), (0, None));
    }

    #[test]
    fn another_name_is_one_nobody_has() {
        let mut own: Vec<OwnTune> = (0..3)
            .map(|n| OwnTune {
                name: save::suggest_name(n),
                ..Default::default()
            })
            .collect();
        for _ in 0..200 {
            let n = next_name(&own, 0).unwrap();
            assert!(own.iter().all(|t| t.name != n), "{n}");
            own[0].name = n;
        }
        own[1].name = "Something else".into();
        assert!(next_name(&own, 1).is_some() && next_name(&own, 9).is_none());
    }
}
