//! The strip shown while an instrument is in hand: the instrument, the beat and the scale, the
//! keys with their notes as the current bindings have them, and, with a sheet open, the lane its
//! notes slide along to the mark.
//!
//! Drawn, not built: what stands still ([`Still`]) is one list of drawing steps made anew when
//! something in it changes, what moves (lamps, sounding keys, the lane) a second one over it. The
//! layout check can't read drawn text, so [`MusicHud::issues`] checks the strip's own.

use godot::classes::control::MouseFilter;
use godot::classes::{
    CanvasLayer, Control, Font, IControl, PanelContainer, StyleBox, Texture2D, TextureRect,
};
use godot::prelude::*;

use super::hud::ABILITY_HOST;
use super::music_input::MusicInput;
use super::{display, glyphs, music_fx, prefs, theme};
use crate::logic::bindings::{Bind, Device};
use crate::logic::display::EDGE;
use crate::logic::music::beat::{BAR, TEMPI};
use crate::logic::music::scale::{self, Button, KEYS, PADS, ROW, Shift};
use crate::logic::music::tunes::{Finished, Guide, Pace, Tune};
use crate::logic::music::{Instrument, Mode};

/// Room inside the strip, and with its frame. Narrow enough to stand beside the feed at 150 %.
const W: f32 = 250.0;
const OUTER_W: f32 = 256.0;
/// The view's bottom edge to the strip.
const BOTTOM: f32 = 4.0;
/// Right edge of the feed at 100 %.
const FEED_END: f32 = 166.0;
/// Each row of keys sits a little further right than the one above, as on a keyboard.
const STAGGER: f32 = 5.0;
/// The mark notes are played at, from the lane's left edge, and the room above a chip.
const MARK: f32 = 34.0;
const SPREAD: f32 = 16.0;
/// Lane pixels per beat (keys, gamepad: its glyphs are wider than letters).
const BEAT_W: [f32; 2] = [34.0, 48.0];
/// Beats behind the mark that are still looked at (the longest note).
const BACK: f64 = 6.0;

/// Cells of `icons.png`.
const ICON_BEAT_OFF: usize = 8;
const ICON_BEAT_ON: usize = 9;
const ICON_EASY: usize = 10;
const ICON_FULL: usize = 11;
const ICON_PLAY: usize = 13;
const LAMP_W: f32 = 12.0;

/// Everything the strip shows.
pub struct View<'a> {
    pub inst: Instrument,
    pub mode: Mode,
    /// Our feet in the UI's 640x360 coordinates.
    pub feet: Vector2,
    /// Notes whose keys are down.
    pub held: Vec<u8>,
    /// Sharp / octave held.
    pub shift: Shift,
    /// The shared beat: bpm and the beat now with its fraction (beat % 4 = place in the bar).
    pub beat: Option<(u16, f64)>,
    pub tempo: u8,
    pub guide: Option<&'a Guide>,
    /// The last time through a tune, for some seconds.
    pub result: Option<Finished>,
    /// Seconds recorded so far.
    pub recording: Option<f64>,
    pub playing_back: bool,
    /// Others playing in the zone.
    pub with: Vec<(String, Instrument)>,
    /// Somebody plays a written tune to the beat that we could join.
    pub join: Option<(String, &'a str)>,
}

// -- drawing steps --------------------------------------------------------------------------------

enum Op {
    Fill(Rect2, Color),
    /// A frame, one pixel wide.
    Frame(Rect2, Color),
    Piece(Rect2, Gd<StyleBox>),
    /// Top left corner, text, colour, width.
    Text(Vector2, GString, Color, f32),
    /// Texture, its part, where, tint.
    Tex(Gd<Texture2D>, Rect2, Rect2, Color),
    /// A small triangle around a point: up or down.
    Arrow(Vector2, bool, Color),
    Tick(Vector2, Color),
}

/// The font of the strip: the larger one with Settings -> Access -> Text size.
#[derive(Clone)]
struct Face {
    font: Option<Gd<Font>>,
    size: i32,
    up: f32,
    h: f32,
}

impl Face {
    fn now() -> Self {
        let t = theme::ui_theme();
        let large = prefs::large_text();
        let font = if large {
            t.get_font("font", "BodyLabel")
        } else {
            t.get_default_font()
        };
        let size = theme::FONT_SMALL;
        let (up, h) = font.as_ref().map_or((7.0, 8.0), |f| {
            (
                f.get_ascent_ex().font_size(size).done(),
                f.get_height_ex().font_size(size).done(),
            )
        });
        Self { font, size, up, h }
    }

    fn width(&self, text: &str) -> f32 {
        self.font.as_ref().map_or(0.0, |f| {
            f.get_string_size_ex(text).font_size(self.size).done().x
        })
    }

    /// `text`, cut to `w` pixels.
    fn fit(&self, text: &str, w: f32) -> String {
        if self.width(text) <= w {
            return text.to_owned();
        }
        let mut s = text.to_owned();
        while s.pop().is_some() {
            let cut = format!("{}..", s.trim_end());
            if self.width(&cut) <= w {
                return cut;
            }
        }
        text.chars().take(1).collect()
    }
}

/// A control that draws a list of steps.
#[derive(GodotClass)]
#[class(base = Control, init)]
pub struct StripPaint {
    base: Base<Control>,
    ops: Vec<Op>,
    face: Option<Face>,
}

#[godot_api]
impl IControl for StripPaint {
    fn draw(&mut self) {
        let Some(face) = self.face.clone() else {
            return;
        };
        let ops = std::mem::take(&mut self.ops);
        let mut b = self.base_mut();
        for op in &ops {
            match op {
                Op::Fill(r, c) => b.draw_rect(*r, *c),
                Op::Frame(r, c) => {
                    let (p, s) = (r.position, r.size);
                    let mut bar = |x, y, w, h| b.draw_rect(Rect2::from_components(x, y, w, h), *c);
                    bar(p.x, p.y, s.x, 1.0);
                    bar(p.x, p.y + s.y - 1.0, s.x, 1.0);
                    bar(p.x, p.y + 1.0, 1.0, s.y - 2.0);
                    bar(p.x + s.x - 1.0, p.y + 1.0, 1.0, s.y - 2.0);
                }
                Op::Piece(r, sb) => b.draw_style_box(sb, *r),
                Op::Text(at, t, c, _) => {
                    if let Some(f) = &face.font {
                        b.draw_string_ex(f, *at + Vector2::new(0.0, face.up), t)
                            .font_size(face.size)
                            .modulate(*c)
                            .done();
                    }
                }
                Op::Tex(t, src, dst, c) => {
                    b.draw_texture_rect_region_ex(t, *dst, *src)
                        .modulate(*c)
                        .done();
                }
                Op::Arrow(at, up, c) => {
                    for i in 0..4 {
                        let w = if *up { 1 + 2 * i } else { 7 - 2 * i } as f32;
                        let y = at.y - 2.0 + i as f32;
                        b.draw_rect(Rect2::from_components(at.x - w / 2.0, y, w, 1.0), *c);
                    }
                }
                Op::Tick(at, c) => {
                    for (x, y) in [(-3, 0), (-2, 1), (-1, 2), (0, 1), (1, 0), (2, -1), (3, -2)] {
                        let p = *at + Vector2::new(x as f32, y as f32);
                        b.draw_rect(Rect2::new(p, Vector2::new(1.0, 2.0)), *c);
                    }
                }
            }
        }
        drop(b);
        self.ops = ops;
    }
}

impl StripPaint {
    fn show(this: &mut Gd<Self>, ops: Vec<Op>, face: &Face) {
        {
            let mut b = this.bind_mut();
            b.ops = ops;
            b.face = Some(face.clone());
        }
        this.queue_redraw();
    }
}

// -- what is in it --------------------------------------------------------------------------------

/// All that the still picture is made from.
#[derive(Clone, PartialEq)]
struct Still {
    inst: Instrument,
    mode: Mode,
    shift: Shift,
    /// Sharp and octave go by taps: whether they are on is written out.
    taps: bool,
    pad: bool,
    /// Bindings, device, text size, contrast.
    epoch: u32,
    scale: f32,
    /// It would cover us in the middle: at the right edge.
    aside: bool,
    tempo: u8,
    /// Tune, notes played, note to play now, beats until it starts.
    tune: Option<(&'static str, usize, Option<usize>, i32)>,
    result: Option<Finished>,
    recording: Option<u32>,
    playing_back: bool,
    with: Vec<(String, Instrument)>,
    join: Option<(String, String)>,
}

/// A note key as drawn.
struct Cell {
    rect: Rect2,
    button: Button,
    note: u8,
    /// The bound input: its label on a cap, or its picture.
    label: GString,
    label_w: f32,
    glyph: Option<Gd<Texture2D>>,
    /// Where the cap and the note's name go.
    cap: Rect2,
    name_at: Vector2,
    name: GString,
    name_w: f32,
}

/// A written note as the lane shows it.
struct Chip {
    label: GString,
    label_w: f32,
    glyph: Option<Gd<Texture2D>>,
    /// Gamepad: the octave trigger to hold.
    octave: i8,
    /// 0 at the tune's lowest note, 1 at its highest.
    height: f32,
    color: Color,
}

/// Pieces of a line, kept together when it wraps.
enum Bit {
    Icon(usize),
    Tex(Gd<Texture2D>),
    Lamps,
    Dot(Color),
    Arrow(bool, Color),
    Text(String, Color),
}

type Group = Vec<Bit>;

const GAP: f32 = 3.0;

pub struct MusicHud {
    root: Gd<PanelContainer>,
    still: Gd<StripPaint>,
    live: Gd<StripPaint>,
    /// The quick bar of play, out of sight meanwhile: its keys are notes now.
    quickbar: Option<Gd<Control>>,
    icons: Option<Gd<Texture2D>>,
    keycap: Gd<StyleBox>,
    face: Face,
    shown: Option<Still>,
    cells: Vec<Cell>,
    /// The key to press next in the tune.
    ring: Option<usize>,
    chips: Vec<Chip>,
    chips_of: Option<(&'static str, bool, Mode, Instrument, u32)>,
    lamps: Option<Vector2>,
    lane: Option<Rect2>,
    /// The tune's place in the lane (it glides to the next note while the guide waits).
    at: f64,
    /// What the moving picture showed: lamp, notes held, lane, notes played.
    moving: (i32, Vec<u8>, i32, usize, usize),
    found: Vec<String>,
}

/// Low to high: ember, lamp, moss, ice. (The colours of the notes in the air.)
fn octave_color(note: u8) -> Color {
    match scale::octave(note) {
        0 => Color::from_rgba8(255, 178, 104, 255),
        1 => Color::from_rgba8(255, 236, 170, 255),
        2 => Color::from_rgba8(160, 232, 180, 255),
        _ => Color::from_rgba8(160, 206, 255, 255),
    }
}

fn note_color(inst: Instrument, note: u8) -> Color {
    // A drum's rows are strengths.
    if inst == Instrument::Drum {
        octave_color(note / ROW * 12)
    } else {
        octave_color(note)
    }
}

/// The picture of a gamepad input (`nodes/glyphs.rs` has the cells).
fn picture(b: Bind) -> Option<Gd<Texture2D>> {
    let g = glyphs::glyph(b);
    let t = g
        .clone()
        .try_cast::<TextureRect>()
        .ok()
        .and_then(|r| r.get_texture());
    g.free();
    t
}

fn bind_of(b: Button) -> Option<Bind> {
    prefs::prompt_bind(&match b {
        Button::Key(k) => format!("note_{}", k + 1),
        Button::Pad(p) => format!("note_pad_{}", p + 1),
    })
}

/// Is there an input for this note, and for what has to be held (or tapped) with it?
fn can(b: Button, need: Shift) -> bool {
    let has = |a: &str| prefs::prompt_bind(a).is_some();
    bind_of(b).is_some()
        && (!need.sharp || has("music_sharp"))
        && match need.octave {
            0 => true,
            o => has(if o < 0 { "music_down" } else { "music_up" }),
        }
}

/// Can all of `tune` be played in this scale with the inputs there are?
pub fn playable(inst: Instrument, mode: Mode, tune: &Tune) -> bool {
    let pad = prefs::prompt_device() == Device::Gamepad;
    inst == Instrument::Drum
        || (0..tune.len())
            .all(|i| scale::button_for(inst, mode, pad, tune.note(i).note, can).is_some())
}

fn sharp_word(s: &Still) -> &'static str {
    if s.taps && s.shift.sharp {
        "sharp: on"
    } else {
        "sharp"
    }
}

/// "0:07"
pub fn clock(secs: f64) -> String {
    let s = secs.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
}

impl MusicHud {
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let mut root = PanelContainer::new_alloc();
        root.set_name("MusicStrip");
        theme::apply(&mut root);
        root.set_theme_type_variation("HudPanel");
        root.set_mouse_filter(MouseFilter::IGNORE);
        let mut still = StripPaint::new_alloc();
        still.set_mouse_filter(MouseFilter::IGNORE);
        let mut live = StripPaint::new_alloc();
        live.set_mouse_filter(MouseFilter::IGNORE);
        still.add_child(&live);
        root.add_child(&still);
        layer.add_child(&root);
        let quickbar = layer
            .find_child_ex(ABILITY_HOST)
            .recursive(true)
            .owned(false)
            .done()
            .and_then(|h| h.get_parent())
            .and_then(|p| p.try_cast::<Control>().ok());
        if let Some(mut q) = quickbar.clone() {
            q.set_visible(false);
        }
        Self {
            root,
            still,
            live,
            quickbar,
            icons: music_fx::texture("icons"),
            keycap: theme::piece_style("keycap"),
            face: Face::now(),
            shown: None,
            cells: Vec::new(),
            ring: None,
            chips: Vec::new(),
            chips_of: None,
            lamps: None,
            lane: None,
            at: 0.0,
            moving: Default::default(),
            found: Vec::new(),
        }
    }

    pub fn update(&mut self, v: &View, dt: f32) {
        let next = v.guide.and_then(next_note);
        let scale = display::ui_scale();
        let now = Still {
            aside: covers(v.feet, scale, prefs::large_text()),
            inst: v.inst,
            mode: v.mode,
            shift: v.shift,
            taps: prefs::ability_mod_toggle(),
            pad: prefs::prompt_device() == Device::Gamepad,
            epoch: prefs::epoch(),
            scale,
            tempo: v.tempo,
            tune: v.guide.map(|g| {
                (
                    g.tune.id.as_str(),
                    g.hits,
                    next,
                    (-g.at).max(0.0).ceil() as i32,
                )
            }),
            result: v.result,
            recording: v.recording.map(|r| r as u32),
            playing_back: v.playing_back,
            with: v.with.clone(),
            join: v.join.as_ref().map(|j| (j.0.clone(), j.1.to_owned())),
        };
        let changed = self.shown.as_ref() != Some(&now);
        if changed {
            if self.shown.as_ref().is_none_or(|s| s.epoch != now.epoch) {
                self.face = Face::now();
                self.keycap = theme::piece_style("keycap");
            }
            self.build(&now, v.guide.map(|g| g.tune));
            self.shown = Some(now);
        }
        self.glide(v.guide, dt);
        // Drawn anew only when a pixel of it changes.
        let lamp = v
            .beat
            .map_or(-1, |b| (b.1.floor() as i64).rem_euclid(BAR.into()) as i32);
        let lane = (self.at * 4.0 * f64::from(BEAT_W[0])) as i32;
        let hits = v.guide.map_or(0, |g| g.hits);
        let first = v.guide.map_or(0, |g| g.next);
        let m = &self.moving;
        if changed || (m.0, m.2, m.3, m.4) != (lamp, lane, hits, first) || m.1 != v.held {
            self.moving = (lamp, v.held.clone(), lane, hits, first);
            self.draw_live(v, lamp, next);
        }
    }

    /// What of the strip's text is cut, outside it or on top of other text (the UI tour).
    pub fn issues(&self) -> Vec<String> {
        let mut out = self.found.clone();
        for p in [&self.still, &self.live] {
            let b = p.bind();
            let texts: Vec<(Rect2, &GString)> = b
                .ops
                .iter()
                .filter_map(|o| match o {
                    Op::Text(at, t, _, w) => {
                        Some((Rect2::new(*at, Vector2::new(*w, self.face.h - 1.0)), t))
                    }
                    _ => None,
                })
                .collect();
            let box_ = Rect2::new(Vector2::ZERO, self.still.get_size());
            for (i, (r, t)) in texts.iter().enumerate() {
                if !box_.encloses(*r) {
                    out.push(format!("'{t}' {r:?} outside the strip {box_:?}"));
                }
                for (q, u) in &texts[i + 1..] {
                    if r.intersects(q.grow(-0.5)) {
                        out.push(format!("'{t}' {r:?} on '{u}' {q:?}"));
                    }
                }
            }
        }
        out
    }

    pub fn free(&mut self) {
        if let Some(mut q) = self.quickbar.take()
            && q.is_instance_valid()
        {
            q.set_visible(true);
        }
        if self.root.is_instance_valid() {
            self.root.queue_free();
        }
    }

    // -- the still picture ------------------------------------------------------------------------

    fn build(&mut self, s: &Still, tune: Option<&'static Tune>) {
        self.found.clear();
        self.lamps = None;
        self.lane = None;
        let mut ops = Vec::new();
        let mut y;
        let (text, dim, lit) = (theme::text(), theme::dim(), theme::COL_ACCENT);

        let mut head = vec![vec![
            Bit::Icon(s.inst.index()),
            Bit::Text(s.inst.name().into(), lit),
        ]];
        head.push(match TEMPI.get(usize::from(s.tempo).wrapping_sub(1)) {
            Some((_, name)) => vec![Bit::Lamps, Bit::Text((*name).into(), text)],
            None => vec![Bit::Icon(ICON_BEAT_OFF), Bit::Text("No beat".into(), dim)],
        });
        if s.inst != Instrument::Drum {
            let icon = match s.mode {
                Mode::Easy => ICON_EASY,
                Mode::Full => ICON_FULL,
            };
            head.push(vec![
                Bit::Icon(icon),
                Bit::Text(s.mode.label().into(), text),
            ]);
        }
        y = self.lines(&mut ops, head, 0.0, true);

        let mut news: Vec<Group> = Vec::new();
        if let Some(r) = s.recording {
            news.push(vec![
                Bit::Dot(theme::bad()),
                Bit::Text(format!("REC {}", clock(f64::from(r))), text),
            ]);
        }
        if s.playing_back {
            news.push(vec![
                Bit::Icon(ICON_PLAY),
                Bit::Text("plays by itself".into(), text),
            ]);
        }
        if let Some((who, tune)) = &s.join {
            news.push(vec![Bit::Text(format!("{who} plays"), text)]);
            news.push(vec![Bit::Text(format!("{tune}:"), lit)]);
            let key = prefs::key_label("music_book");
            news.push(vec![
                Bit::Text(key, theme::COL_KEY),
                Bit::Text("to join".into(), text),
            ]);
        } else if let Some((who, inst)) = s.with.first() {
            let more = match s.with.len() - 1 {
                0 => String::new(),
                n => format!(" and {n} more"),
            };
            let line = format!("with {who} ({}){more}", inst.key());
            news.push(vec![Bit::Text(line, theme::COL_CHAT)]);
        }
        if let (None, Some(f)) = (tune, s.result) {
            let line = format!("{} of {} notes", f.hits, f.of);
            news.push(vec![Bit::Text(line, lit)]);
        }
        if !news.is_empty() {
            y = self.lines(&mut ops, news, y + 1.0, false);
        }

        if let (Some(tune), Some((_, hits, _, wait))) = (tune, s.tune) {
            let state = if wait > 0 {
                Bit::Text(format!("{wait}.."), lit)
            } else if let Some(f) = s.result {
                Bit::Text(format!("last time {} of {}", f.hits, f.of), lit)
            } else {
                Bit::Text(format!("{hits} of {}", tune.len()), text)
            };
            let mut line = vec![vec![Bit::Text(tune.name.clone(), lit)], vec![state]];
            if s.inst == Instrument::Drum {
                line.insert(1, vec![Bit::Text("any stroke".into(), dim)]);
            }
            y = self.lines(&mut ops, line, y + 1.0, true) + 1.0;
            self.make_chips(s, tune);
            let r = Rect2::from_components(0.0, y, W, self.chip_h(s.pad) + SPREAD + 2.0);
            ops.push(Op::Fill(r, theme::alpha(theme::COL_PIT, 0.85)));
            self.lane = Some(r);
            y += r.size.y;
        }

        y = self.keys(&mut ops, s, y + 2.0);
        self.ring = tune
            .filter(|_| s.inst != Instrument::Drum)
            .zip(s.tune.and_then(|t| t.2))
            .and_then(|(t, i)| scale::button_for(s.inst, s.mode, s.pad, t.note(i).note, can))
            .filter(|(_, need)| !s.pad || need.octave == s.shift.octave)
            .and_then(|(b, _)| self.cells.iter().position(|c| c.button == b));

        if s.pad {
            y = self.lines(&mut ops, self.triggers(s, tune), y + 1.0, false);
        }
        let mut foot: Vec<Group> = Vec::new();
        let mut hint = |key: String, what: &str| {
            if key != "-" {
                foot.push(vec![
                    Bit::Text(key, theme::COL_KEY),
                    Bit::Text(what.into(), dim),
                ]);
            }
        };
        let away = format!("[{}]", MusicInput::away(s.pad).label());
        let busy = tune.is_some() || s.playing_back;
        if busy {
            hint(away, "stop");
            hint(prefs::key_label("music_book"), "tune book");
            hint(prefs::key_label("music_beat"), "beat");
        } else {
            hint(prefs::key_label("music_book"), "tune book");
            hint(prefs::key_label("music_beat"), "beat");
            if s.inst != Instrument::Drum {
                hint(prefs::key_label("music_scale"), "scale");
                if s.mode == Mode::Full && !s.pad {
                    hint(prefs::key_label("music_sharp"), sharp_word(s));
                }
            }
            let rec = if s.recording.is_some() {
                "stop recording"
            } else {
                "record"
            };
            hint(prefs::key_label("music_record"), rec);
            hint(away, "put away");
        }
        y = self.lines(&mut ops, foot, y + 1.0, false);

        let h = y.ceil();
        self.still.set_custom_minimum_size(Vector2::new(W, h));
        self.live.set_size(Vector2::new(W, h));
        // (Names and signs of the world showed through the strip.)
        let back = Rect2::from_components(-2.0, -1.0, W + 4.0, h + 2.0);
        ops.insert(0, Op::Fill(back, theme::alpha(theme::COL_PIT, 0.6)));
        self.root.reset_size();
        let size = self.root.get_combined_minimum_size();
        self.root.set_size(size);
        // Beside the feed at every UI scale (it grows about the middle of the bottom edge).
        let middle = (display_w() - OUTER_W) / 2.0;
        let half = display_w() / 2.0;
        let clear = half - (half - FEED_END * s.scale - 2.0) / s.scale;
        let x = if s.aside {
            display_w() - EDGE - OUTER_W
        } else {
            middle.max(clear).round()
        };
        self.root
            .set_position(Vector2::new(x, 360.0 - BOTTOM - size.y));
        StripPaint::show(&mut self.still, ops, &self.face);
    }

    fn bit_size(&self, b: &Bit) -> Vector2 {
        match b {
            Bit::Icon(_) => Vector2::new(16.0, 16.0),
            Bit::Tex(_) => Vector2::new(14.0, 14.0),
            Bit::Lamps => Vector2::new(LAMP_W * BAR as f32 + 4.0, 16.0),
            Bit::Dot(_) => Vector2::new(6.0, 6.0),
            Bit::Arrow(..) => Vector2::new(7.0, 4.0),
            Bit::Text(t, _) => Vector2::new(self.face.width(t), self.face.h),
        }
    }

    /// Sets groups in as many lines as they need, from `y` down; returns where they end. `apart`:
    /// a line takes the whole width.
    fn lines(&mut self, ops: &mut Vec<Op>, groups: Vec<Group>, mut y: f32, apart: bool) -> f32 {
        let mut rows: Vec<(f32, Vec<(f32, Group)>)> = Vec::new();
        for mut g in groups {
            let mut w = self.group_w(&g);
            if w > W {
                // (Somebody's very long name.)
                let rest = w - g.last().map_or(0.0, |b| self.bit_size(b).x);
                if let Some(Bit::Text(t, _)) = g.last_mut() {
                    *t = self.face.fit(t, W - rest);
                }
                w = self.group_w(&g);
            }
            match rows.last_mut() {
                Some((used, row)) if *used + 6.0 + w <= W => {
                    *used += 6.0 + w;
                    row.push((w, g));
                }
                _ => rows.push((w, vec![(w, g)])),
            }
        }
        for (used, row) in rows {
            let h = row
                .iter()
                .flat_map(|(_, g)| g)
                .map(|b| self.bit_size(b).y)
                .fold(0.0, f32::max);
            let gap = 6.0
                + if apart && row.len() > 1 {
                    ((W - used) / (row.len() - 1) as f32).floor()
                } else {
                    0.0
                };
            let mut x = 0.0;
            for (w, g) in row {
                let mut bx = x;
                for b in g {
                    let s = self.bit_size(&b);
                    let at = Vector2::new(bx, y + ((h - s.y) / 2.0).ceil());
                    self.set_bit(ops, b, at, s);
                    bx += s.x + GAP;
                }
                x += w + gap;
            }
            y += h;
        }
        y
    }

    fn group_w(&self, g: &Group) -> f32 {
        let w: f32 = g.iter().map(|b| self.bit_size(b).x).sum();
        w + GAP * (g.len() as f32 - 1.0)
    }

    fn set_bit(&mut self, ops: &mut Vec<Op>, b: Bit, at: Vector2, s: Vector2) {
        match b {
            Bit::Icon(i) => self.icon(ops, i, at, Color::WHITE),
            Bit::Tex(t) => ops.push(whole(t, at)),
            Bit::Lamps => self.lamps = Some(at),
            Bit::Dot(c) => {
                let v = |x: f32, y: f32, w, h| {
                    Op::Fill(Rect2::from_components(at.x + x, at.y + y, w, h), c)
                };
                ops.push(v(1.0, 0.0, 4.0, 6.0));
                ops.push(v(0.0, 1.0, 6.0, 4.0));
            }
            Bit::Arrow(up, c) => {
                ops.push(Op::Arrow(at + Vector2::new(3.5, 2.0), up, c));
            }
            Bit::Text(t, c) => ops.push(Op::Text(at, (&t).into(), c, s.x)),
        }
    }

    fn icon(&self, ops: &mut Vec<Op>, i: usize, at: Vector2, tint: Color) {
        if let Some(t) = &self.icons {
            let size = Vector2::new(16.0, 16.0);
            let src = Rect2::new(Vector2::new(i as f32 * 16.0, 0.0), size);
            ops.push(Op::Tex(t.clone(), src, Rect2::new(at, size), tint));
        }
    }

    /// The triggers' and the sharp button's meaning, lit while held.
    fn triggers(&self, s: &Still, tune: Option<&'static Tune>) -> Vec<Group> {
        let drum = s.inst == Instrument::Drum;
        let want = s
            .tune
            .and_then(|t| t.2)
            .zip(tune)
            .and_then(|(i, t)| scale::button_for(s.inst, s.mode, true, t.note(i).note, can))
            .filter(|_| !drum)
            .map(|b| b.1.octave);
        let mut out = Vec::new();
        for (action, oct, word) in [
            ("music_down", -1, if drum { "softer" } else { "lower" }),
            ("music_up", 1, if drum { "stronger" } else { "higher" }),
        ] {
            let Some(b) = prefs::prompt_bind(action) else {
                continue;
            };
            let is = s.shift.octave == oct;
            let c = if is || want == Some(oct) {
                theme::COL_ACCENT
            } else {
                theme::dim()
            };
            // (Taps: what is on, and whether the next note asks for one here.)
            let tap = want.is_some_and(|w| w != s.shift.octave && (w == oct || is && w == 0));
            let word = match (s.taps, tap, is) {
                (true, true, _) => format!("{word}: tap"),
                (true, _, true) => format!("{word}: on"),
                _ => word.to_owned(),
            };
            out.push(vec![
                picture(b).map_or_else(|| Bit::Text(b.label(), theme::COL_KEY), Bit::Tex),
                Bit::Arrow(oct > 0, c),
                Bit::Text(word, c),
            ]);
        }
        if s.mode == Mode::Full
            && !drum
            && let Some(b) = prefs::prompt_bind("music_sharp")
        {
            let c = if s.shift.sharp {
                theme::COL_ACCENT
            } else {
                theme::dim()
            };
            out.push(vec![
                picture(b).map_or_else(|| Bit::Text(b.label(), theme::COL_KEY), Bit::Tex),
                Bit::Text(sharp_word(s).into(), c),
            ]);
        }
        out
    }

    /// The note keys; returns where they end.
    fn keys(&mut self, ops: &mut Vec<Op>, s: &Still, y: f32) -> f32 {
        self.cells.clear();
        let drum = s.inst == Instrument::Drum;
        let n = if s.pad { PADS } else { KEYS };
        let row_of = if s.pad { PADS } else { ROW };
        // (Buttons that are on nothing have no place: one hand has fewer. None at all: as ever.)
        let bound = |i: u8| {
            bind_of(if s.pad {
                Button::Pad(i)
            } else {
                Button::Key(i)
            })
            .is_some()
        };
        let per_row = (0..n)
            .filter(|i| bound(*i))
            .map(|i| i % row_of + 1)
            .max()
            .unwrap_or(row_of);
        let mut raw = Vec::new();
        for i in (0..n).filter(|i| i % row_of < per_row) {
            let button = if s.pad {
                Button::Pad(i)
            } else {
                Button::Key(i)
            };
            let bind = bind_of(button);
            let glyph = bind.filter(|_| s.pad).and_then(picture);
            let label = match bind {
                Some(b) if glyph.is_none() => b.label(),
                Some(_) => String::new(),
                None => "-".to_owned(),
            };
            let note = scale::note(s.inst, s.mode, button, s.shift);
            raw.push((button, note, label, glyph));
        }
        let face = self.face.clone();
        let cap_w = |label: &str, glyph: bool| {
            if glyph {
                14.0
            } else {
                (face.width(label) + 6.0).max(13.0)
            }
        };
        let cap_h = if s.pad { 14.0 } else { face.h + 5.0 };
        // A drum's strokes are the same in every row: named once, above, the rows by strength.
        let words = ["soft", "plain", "strong"];
        let side = if drum && !s.pad {
            words.iter().map(|w| face.width(w)).fold(0.0, f32::max) + 4.0
        } else {
            0.0
        };
        let stagger = if s.pad { 0.0 } else { STAGGER };
        let most_name = raw
            .iter()
            .map(|r| face.width(scale::note_name(s.inst, r.1)))
            .fold(0.0, f32::max);
        let most_cap = raw
            .iter()
            .map(|r| cap_w(&r.2, r.3.is_some()))
            .fold(0.0, f32::max);
        let cw = ((W - side - stagger * 2.0) / f32::from(per_row)).floor();
        // Side by side, or (long key names, large text) the note under its key.
        let tall = !drum && most_cap + 2.0 + most_name > cw - 2.0;
        let rh = if tall { cap_h + face.h + 1.0 } else { cap_h };
        let mut top = y;
        if drum {
            let names: Vec<(&str, f32)> = scale::DRUM_STROKES
                .iter()
                .cycle()
                .take(usize::from(per_row))
                .map(|n| (*n, face.width(n)))
                .collect();
            // (Neighbours too long to stand side by side take turns on two lines.)
            let clash = names.windows(2).any(|p| (p[0].1 + p[1].1) / 2.0 + 2.0 > cw);
            for (i, (name, w)) in names.iter().enumerate() {
                let line = if clash && i % 2 == 1 { face.h } else { 0.0 };
                let x = cw * i as f32 + stagger + (cw - w) / 2.0;
                let at = Vector2::new(x.clamp(0.0, W - w).round(), top + line);
                ops.push(Op::Text(at, (*name).into(), theme::text(), *w));
            }
            top += face.h * if clash { 2.0 } else { 1.0 } + 1.0;
        }
        let rows = n / row_of;
        for (i, (button, note, label, glyph)) in raw.into_iter().enumerate() {
            let (row, col) = (i as u8 / per_row, i as u8 % per_row);
            // The high row on top.
            let down = f32::from(rows - 1 - row);
            let rect = Rect2::from_components(
                stagger * down + cw * f32::from(col),
                top + down * (rh + 1.0),
                cw - 1.0,
                rh,
            );
            let label = face.fit(&label, cw - 8.0);
            let kw = cap_w(&label, glyph.is_some());
            let name = if drum {
                ""
            } else {
                scale::note_name(s.inst, note)
            };
            let nw = face.width(name);
            let mid = |w: f32| ((rect.size.x - w) / 2.0).floor();
            let (cap_x, name_at) = if tall {
                (mid(kw), Vector2::new(mid(nw), cap_h))
            } else if drum {
                (mid(kw), Vector2::ZERO)
            } else {
                let x = mid(kw + 2.0 + nw).max(1.0);
                (x, Vector2::new(x + kw + 2.0, ((rh - face.h) / 2.0).ceil()))
            };
            let cap = Rect2::new(
                rect.position + Vector2::new(cap_x, 0.0),
                Vector2::new(kw, cap_h),
            );
            let cell = Cell {
                rect,
                button,
                note,
                label_w: face.width(&label),
                label: (&label).into(),
                glyph,
                cap,
                name_at: rect.position + name_at,
                name: name.into(),
                name_w: nw,
            };
            self.set_cell(ops, &cell, s.inst, false);
            self.cells.push(cell);
        }
        if side > 0.0 {
            for (row, word) in words.iter().enumerate() {
                let down = 2.0 - row as f32;
                let at = Vector2::new(
                    W - side + 4.0,
                    top + down * (rh + 1.0) + ((rh - face.h) / 2.0).ceil(),
                );
                ops.push(Op::Text(
                    at,
                    (*word).into(),
                    octave_color(row as u8 * 12),
                    face.width(word),
                ));
            }
        }
        top + f32::from(rows) * (rh + 1.0)
    }

    fn set_cell(&self, ops: &mut Vec<Op>, c: &Cell, inst: Instrument, lit: bool) {
        let color = note_color(inst, c.note);
        // (Quick notes would flash: with the calm picture a sounding key has a frame.)
        let calm = prefs::no_fast_blinks();
        let (back, name) = if lit && !calm {
            (theme::COL_HOT, theme::COL_INK)
        } else {
            (theme::alpha(theme::COL_PIT, 0.8), color)
        };
        ops.push(Op::Fill(c.rect, back));
        // The octave's colour along the foot of the key.
        let foot = Rect2::new(
            c.rect.position + Vector2::new(0.0, c.rect.size.y - 1.0),
            Vector2::new(c.rect.size.x, 1.0),
        );
        ops.push(Op::Fill(foot, color));
        if lit && calm {
            ops.push(Op::Frame(c.rect, color));
        }
        match &c.glyph {
            Some(t) => ops.push(whole(t.clone(), c.cap.position)),
            None => {
                ops.push(Op::Piece(c.cap, self.keycap.clone()));
                let x = ((c.cap.size.x - c.label_w) / 2.0).round();
                let at = c.cap.position + Vector2::new(x, 2.0);
                ops.push(Op::Text(at, c.label.clone(), theme::COL_INK, c.label_w));
            }
        }
        if !c.name.is_empty() {
            ops.push(Op::Text(c.name_at, c.name.clone(), name, c.name_w));
        }
    }

    // -- the lane ---------------------------------------------------------------------------------

    fn chip_h(&self, pad: bool) -> f32 {
        if pad { 14.0 } else { self.face.h + 3.0 }
    }

    fn make_chips(&mut self, s: &Still, tune: &'static Tune) {
        let of = (tune.id.as_str(), s.pad, s.mode, s.inst, s.epoch);
        if self.chips_of == Some(of) {
            return;
        }
        self.chips_of = Some(of);
        self.at = -1.0;
        let notes = || (0..tune.len()).map(|i| tune.note(i));
        let low = notes().map(|n| n.note).min().unwrap_or(0);
        let high = notes().map(|n| n.note).max().unwrap_or(0);
        let drum = s.inst == Instrument::Drum;
        self.chips = notes()
            .map(|n| {
                let how = scale::button_for(s.inst, s.mode, s.pad, n.note, can).filter(|_| !drum);
                let bind = how.and_then(|(b, _)| bind_of(b));
                let glyph = bind.filter(|_| s.pad).and_then(picture);
                let sharp = how.is_some_and(|h| h.1.sharp);
                let label = match bind {
                    Some(b) if glyph.is_none() => b.label(),
                    _ => String::new(),
                };
                let label = format!("{}{label}", if sharp { "+" } else { "" });
                let room = n.len as f32 * BEAT_W[usize::from(s.pad)] - 2.0;
                let label = self.face.fit(&label, room.max(12.0));
                Chip {
                    label_w: self.face.width(&label),
                    label: (&label).into(),
                    glyph,
                    octave: how.map_or(0, |h| h.1.octave),
                    height: f32::from(n.note - low) / f32::from((high - low).max(1)),
                    color: octave_color(n.note),
                }
            })
            .collect();
    }

    fn glide(&mut self, guide: Option<&Guide>, dt: f32) {
        let Some(g) = guide else { return };
        let off = g.at - self.at;
        self.at = if g.pace == Pace::Waiting && off > 0.0 && off < 8.0 {
            // (Quick enough to be there for the next note.)
            self.at
                + (off * f64::from(1.0 - (-dt * 14.0).exp()))
                    .max(0.004)
                    .min(off)
        } else {
            g.at
        };
    }

    fn draw_live(&mut self, v: &View, lamp: i32, next: Option<usize>) {
        let mut ops = std::mem::take(&mut self.live.bind_mut().ops);
        ops.clear();
        if let Some(at) = self.lamps {
            for i in 0..BAR as i32 {
                let p = at + Vector2::new(i as f32 * LAMP_W, 0.0);
                let on = i == lamp;
                // The first of the bar burns brightest and has a step under it.
                let tint = if on && i != 0 { 0.8 } else { 1.0 };
                let icon = if on { ICON_BEAT_ON } else { ICON_BEAT_OFF };
                self.icon(&mut ops, icon, p, Color::from_rgb(tint, tint, tint));
                if i == 0 {
                    let c = if on { theme::COL_HOT } else { theme::COL_BRASS };
                    let r = Rect2::from_components(p.x + 4.0, p.y + 15.0, 8.0, 1.0);
                    ops.push(Op::Fill(r, c));
                }
            }
        }
        if let (Some(g), Some(lane)) = (v.guide, self.lane) {
            self.draw_lane(&mut ops, g, lane, next);
        }
        for c in &self.cells {
            if v.held.contains(&c.note) {
                self.set_cell(&mut ops, c, v.inst, true);
            }
        }
        if let Some(c) = self.ring.and_then(|i| self.cells.get(i)) {
            ops.push(Op::Frame(c.rect.grow(1.0), theme::COL_HOT));
            ops.push(Op::Frame(c.rect, theme::COL_KINDLE));
        }
        StripPaint::show(&mut self.live, ops, &self.face);
    }

    fn draw_lane(&self, ops: &mut Vec<Op>, g: &Guide, lane: Rect2, next: Option<usize>) {
        let pad = self.shown.as_ref().is_some_and(|s| s.pad);
        let ppb = BEAT_W[usize::from(pad)];
        let (left, right) = (lane.position.x, lane.end().x);
        let (top, foot) = (lane.position.y, lane.end().y);
        let x_of = |d: f64| (left + MARK + d as f32 * ppb).round();
        let ahead = f64::from((W - MARK) / ppb);
        let at = self.at;
        let mut bar = ((at - 1.0) / f64::from(BAR)).ceil() * f64::from(BAR);
        while bar - at < ahead {
            let x = x_of(bar - at) - 2.0;
            if x > left {
                let r = Rect2::from_components(x, top, 1.0, lane.size.y);
                ops.push(Op::Fill(r, theme::COL_IRON_DARK));
            }
            bar += f64::from(BAR);
        }
        let mark = Rect2::from_components(left + MARK - 1.0, top, 1.0, lane.size.y);
        ops.push(Op::Fill(mark, theme::COL_HOT));
        ops.push(Op::Arrow(
            Vector2::new(left + MARK - 0.5, top + 1.5),
            false,
            theme::COL_HOT,
        ));

        let ch = self.chip_h(pad);
        // To the beat it goes round: the start of the next time follows the end of this one.
        let again = (g.pace != Pace::Waiting).then(|| g.tune.beats());
        for i in 0..g.tune.len() {
            let n = g.tune.note(i);
            for (d, this) in [(n.beat - at, true)]
                .into_iter()
                .chain(again.map(|b| (n.beat - at + b, false)))
            {
                if d < -BACK || d > ahead {
                    continue;
                }
                let x = x_of(d);
                let end = x + n.len as f32 * ppb - 2.0;
                let (x0, x1) = (x.max(left), end.min(right));
                if x1 - x0 < 1.0 {
                    continue;
                }
                let c = &self.chips[i];
                let y = (foot - 1.0 - ch - c.height * SPREAD).round();
                let r = Rect2::from_components(x0, y, x1 - x0, ch);
                let played = this && g.played(i);
                let now = this && next == Some(i);
                let missed = this && !played && next.is_none_or(|n| i < n);
                let (fill, ink) = if now {
                    (theme::COL_HOT, theme::COL_INK)
                } else if played {
                    (theme::COL_WELL, theme::good())
                } else if missed {
                    (theme::COL_WELL, theme::dim())
                } else {
                    (c.color.darkened(0.22), theme::COL_INK)
                };
                ops.push(Op::Fill(r, fill));
                if now || played || missed {
                    let rim = if now {
                        theme::COL_KINDLE
                    } else if played {
                        theme::good()
                    } else {
                        theme::COL_IRON
                    };
                    ops.push(Op::Frame(r, rim));
                }
                if played {
                    let m = Vector2::new(x + 6.0, y + (ch / 2.0).floor() - 1.0);
                    if m.x - 3.0 > left && m.x + 4.0 < right {
                        ops.push(Op::Tick(m, ink));
                    }
                    continue;
                }
                let w = c.glyph.as_ref().map_or(c.label_w, |_| 14.0);
                let mut lx = x + 2.0;
                if c.glyph.is_some() {
                    lx = x + 1.0;
                }
                if lx < left || lx + w > right {
                    continue;
                }
                match &c.glyph {
                    Some(t) => {
                        ops.push(whole(t.clone(), Vector2::new(lx, y)));
                        if c.octave != 0 && lx + w + 7.0 < right {
                            let p = Vector2::new(lx + w + 3.5, y + (ch / 2.0).floor());
                            ops.push(Op::Arrow(p, c.octave > 0, ink));
                        }
                    }
                    None => ops.push(Op::Text(
                        Vector2::new(lx, y + ((ch - self.face.h) / 2.0).ceil()),
                        c.label.clone(),
                        ink,
                        w,
                    )),
                }
            }
        }
    }
}

/// Room a standing body takes to either side.
const BODY: f32 = 18.0;

/// How far the camera has to look aside for the strip to stand beside the player rather than over
/// them (a grown strip fits neither in the middle nor at the edge). `shifted`: how far it does now.
pub fn make_way(feet: Vector2, shifted: f32) -> f32 {
    let scale = display::ui_scale();
    way(
        Vector2::new(feet.x + shifted, feet.y),
        scale,
        prefs::large_text(),
    )
}

fn way(feet: Vector2, scale: f32, large: bool) -> f32 {
    const MOST: f32 = 160.0;
    let right = display_w() - EDGE - OUTER_W * scale;
    let half = display_w() / 2.0;
    let over =
        feet.y > strip_top(scale, large) && (feet.x - half).abs() < OUTER_W / 2.0 * scale + BODY;
    let need = (feet.x + BODY + 6.0 - right).ceil();
    if over && need > 0.0 && need <= MOST {
        need
    } else {
        0.0
    }
}

/// Top of the strip with a tune on it.
fn strip_top(scale: f32, large: bool) -> f32 {
    360.0 - BOTTOM - if large { 165.0 } else { 126.0 } * scale
}

/// Would the strip (with a tune on it, so that opening one moves nothing) lie over somebody
/// standing at `feet`, and not at the right edge?
fn covers(feet: Vector2, scale: f32, large: bool) -> bool {
    let top = strip_top(scale, large);
    let right = display_w() - EDGE - OUTER_W * scale;
    let half = display_w() / 2.0;
    feet.y > top && (feet.x - half).abs() < OUTER_W / 2.0 * scale + BODY && feet.x + BODY < right
}

fn display_w() -> f32 {
    crate::logic::display::VIEW_W
}

/// All of a texture at its own size.
fn whole(t: Gd<Texture2D>, at: Vector2) -> Op {
    let size = t.get_size();
    Op::Tex(
        t,
        Rect2::new(Vector2::ZERO, size),
        Rect2::new(at, size),
        Color::WHITE,
    )
}

/// The first note still to be played this time.
fn next_note(g: &Guide) -> Option<usize> {
    (g.next..g.tune.len()).find(|i| !g.played(*i))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_steps_aside_only_where_that_helps() {
        let at = |x, y, f| covers(Vector2::new(x, y), f, false);
        assert!(at(310.0, 285.0, 1.0), "in the middle, low in the view");
        assert!(!at(310.0, 200.0, 1.0), "above it");
        assert!(!at(500.0, 285.0, 1.0), "beside it");
        assert!(!at(400.0, 285.0, 1.0), "the right edge covers them too");
        assert!(!at(310.0, 285.0, 1.5), "no room at 150 %");
    }

    #[test]
    fn the_camera_makes_way_for_a_grown_strip() {
        let feet = Vector2::new(320.0, 280.0);
        assert_eq!(way(feet, 1.0, false), 0.0, "there is room at the edge");
        for scale in [1.25, 1.5] {
            let by = way(feet, scale, true);
            assert!(by > 0.0, "{scale}");
            assert!(
                covers(Vector2::new(320.0 - by, 280.0), scale, true),
                "moves to the edge"
            );
        }
        assert_eq!(
            way(Vector2::new(320.0, 90.0), 1.5, false),
            0.0,
            "far above it"
        );
        assert_eq!(
            way(Vector2::new(600.0, 280.0), 1.5, false),
            0.0,
            "never for that much"
        );
    }
}
