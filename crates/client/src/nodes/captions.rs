//! Sound captions on screen (Settings -> Access -> Sound captions; `logic/sounds.rs` says which
//! sounds have one, `logic/captions.rs` which lines stay): up to three subtitle lines under
//! the fight or over it, wherever the HUD leaves room, never in the middle of the view. Each says who makes the sound and where it is from the player. Body text (the larger
//! font with Settings -> Access -> Text size).

use std::cell::{Cell, RefCell};

use godot::classes::control::MouseFilter;
use godot::classes::{CanvasLayer, Control, Label, VBoxContainer};
use godot::prelude::*;

use crate::logic::captions::{self as logic, EARSHOT, MAX_LINES, Queue, SECS};
use crate::logic::math::{Rect, V2};
use crate::logic::sounds::Rank;

thread_local! {
    static QUEUE: RefCell<Queue> = const { RefCell::new(Queue::new()) };
    /// The view centre and the player (world).
    static VIEW: Cell<V2> = const { Cell::new(V2::new(0.0, 0.0)) };
    static PLAYER: Cell<V2> = const { Cell::new(V2::new(0.0, 0.0)) };
}

/// Width of the caption column at first.
const W: f32 = 260.0;
/// Seconds between two looks for more room, at first and at most.
const WIDER_SECS: (f32, f32) = (1.0, 8.0);
/// Above the menus: in co-op the world goes on behind them.
const LAYER: i32 = 101;

/// What is over the play view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cover {
    No,
    /// A menu, and the world goes on (co-op): the captions show over it.
    Menu,
    /// The game stands still (a menu alone), or the developer tools hide the HUD: hidden, and
    /// their time stands still too.
    Frozen,
}

fn push(what: &str, pos: Option<V2>, rank: Rank) {
    if !super::prefs::captions() {
        return;
    }
    let from = pos.map_or(String::new(), |p| logic::direction(PLAYER.get(), p));
    let secs = SECS * super::prefs::notice_time();
    QUEUE.with(|q| {
        let mut q = q.borrow_mut();
        if q.push(what, &from, rank, secs)
            && let Some(l) = q.lines.last()
        {
            godot_print!("[caption] {}", l.text());
        }
    });
}

fn in_view(p: V2) -> bool {
    let d = p - VIEW.get();
    d.x.abs() < 320.0 && d.y.abs() < 180.0
}

/// A sound was played (`nodes::audio`): caption it if it tells something.
pub fn cue(event: &str, pos: Option<V2>) {
    if !super::prefs::captions() {
        return;
    }
    let seen = pos.is_none_or(in_view);
    if let Some((text, rank)) = logic::caption(event, super::prefs::captions_all(), seen) {
        push(text, pos, rank);
    }
}

/// A line of its own whenever captions are on: a sound that means something else here than its
/// name says (played with `audio::play_untold`).
pub fn always(what: &str, pos: Option<V2>, rank: Rank) {
    push(what, pos, rank);
}

/// Something worth a line that is more than a sound's name (captions on All).
pub fn tell(what: &str, pos: Option<V2>, rank: Rank) {
    if super::prefs::captions_all()
        && pos.is_none_or(|p| (p - PLAYER.get()).length() < EARSHOT * 1.5)
    {
        push(what, pos, rank);
    }
}

/// A boss winds up a move, nowhere in particular (the UI tour).
pub fn boss_telegraph(boss: &str, attack: &str) {
    push(&logic::wind_up(boss, attack, true), None, Rank::Main);
}

/// A foe winds up a move at `at` (`game/encounter.rs`). Bosses always; the others with captions on
/// All, when it is meant for the player (`aimed`) or cannot be seen.
pub fn wind_up(name: &str, attack: &str, boss: bool, aimed: bool, at: V2) {
    if boss {
        push(&logic::wind_up(name, attack, true), Some(at), Rank::Main);
    } else if (aimed || !in_view(at)) && (at - VIEW.get()).length() < EARSHOT {
        tell(&logic::wind_up(name, attack, false), Some(at), Rank::Near);
    }
}

/// A boss roars: it wakes, or its next phase begins.
pub fn roar(boss: &str, at: V2) {
    push(&logic::roar(boss), Some(at), Rank::Main);
}

/// A friend pings (`game/coop.rs`): 1 help, 3 loot, 4 danger, else just "here".
pub fn ping(who: &str, kind: u8, at: V2) {
    match kind {
        1 => push(&format!("{who} calls for help"), Some(at), Rank::Vital),
        4 => push(&format!("{who} warns: danger"), Some(at), Rank::Main),
        3 => tell(&format!("{who} pings: loot"), Some(at), Rank::Near),
        _ => tell(&format!("{who} pings: here"), Some(at), Rank::Near),
    }
}

/// A teammate went down (`game/combat.rs`), at `at` if they are here.
pub fn ally_down_at(name: &str, at: Option<V2>) {
    push(&format!("{name} calls for help: down"), at, Rank::Vital);
}

/// A teammate went down, nowhere in particular (the UI tour).
pub fn ally_down(name: &str) {
    ally_down_at(name, None);
}

/// The camera's view centre and the player's middle.
pub fn set_view(view: V2, player: V2) {
    VIEW.set(view);
    PLAYER.set(player);
}

/// Drops every caption (session end, UI tour).
pub fn clear() {
    QUEUE.with(|q| q.borrow_mut().lines.clear());
}

/// The caption strip (one per session, on its own canvas layer).
pub struct Captions {
    layer: Gd<CanvasLayer>,
    col: Gd<VBoxContainer>,
    labels: Vec<Gd<Label>>,
    /// Where the strip is. It stays while its lines do, unless something comes there.
    at: Option<V2>,
    /// How far it had to give in ([`logic::FITS`]).
    fit: usize,
    /// Width of the column, of each line's text, and the frames until its height is right.
    w: f32,
    widths: [f32; MAX_LINES],
    settle: u8,
    /// The other pieces on screen, looked up ten times a second while there are captions.
    taken: Vec<Rect>,
    taken_t: f32,
    /// Having given in: seconds until it looks for more room, and how long it waits next time
    /// (longer each time it did not work out).
    wider_t: f32,
    wider_wait: f32,
}

impl Captions {
    pub fn new(parent: &mut Gd<Node>) -> Self {
        let mut layer = CanvasLayer::new_alloc();
        layer.set_name("Captions");
        layer.set_layer(LAYER);
        let mut root = Control::new_alloc();
        root.set_mouse_filter(MouseFilter::IGNORE);
        root.set_size(Vector2::new(640.0, 360.0));
        super::theme::apply(&mut root);
        let mut col = VBoxContainer::new_alloc();
        col.set_name("CaptionLines");
        col.set_mouse_filter(MouseFilter::IGNORE);
        col.set_alignment(godot::classes::box_container::AlignmentMode::END);
        col.add_theme_constant_override("separation", 1);
        col.set_size(Vector2::new(W, 0.0));
        let labels = (0..MAX_LINES)
            .map(|_| {
                let mut l = Label::new_alloc();
                l.set_theme_type_variation("FeedLabel");
                l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
                l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
                l.set_custom_minimum_size(Vector2::new(W, 0.0));
                l.add_theme_color_override("font_color", super::theme::text());
                l.set_mouse_filter(MouseFilter::IGNORE);
                l.set_visible(false);
                col.add_child(&l);
                l
            })
            .collect();
        root.add_child(&col);
        layer.add_child(&root);
        parent.add_child(&layer);
        Self {
            layer,
            col,
            labels,
            at: None,
            fit: 0,
            w: W,
            widths: [0.0; MAX_LINES],
            settle: 0,
            taken: Vec::new(),
            taken_t: 0.0,
            wider_t: WIDER_SECS.0,
            wider_wait: WIDER_SECS.0,
        }
    }

    /// Per frame: ages the lines, writes them and finds their place. `player`: where they are in
    /// the view.
    pub fn tick(&mut self, dt: f32, cover: Cover, player: Option<Rect>) {
        if cover == Cover::Frozen {
            self.layer.set_visible(false);
            return;
        }
        let any = QUEUE.with(|q| {
            let mut q = q.borrow_mut();
            q.tick(dt);
            let (widest, room) = logic::FITS[self.fit];
            let shown = q.best(room);
            let mut w: f32 = 0.0;
            for (i, l) in self.labels.iter_mut().enumerate() {
                let line = shown.get(i).and_then(|i| q.lines.get(*i));
                if let Some(line) = line {
                    let text = line.text();
                    if l.get_text() != text.as_str() {
                        l.set_text(&text);
                        self.widths[i] = super::theme::text_width(l, &text) + 10.0;
                    }
                    w = w.max(self.widths[i]);
                }
                if l.is_visible() != line.is_some() {
                    l.set_visible(line.is_some());
                }
            }
            // Only as wide as the longest line.
            let w = w.min(widest).ceil();
            if !q.lines.is_empty() && w != self.w {
                self.w = w;
                for l in &mut self.labels {
                    l.set_custom_minimum_size(Vector2::new(w, 0.0));
                }
                self.col.set_size(Vector2::new(w, 0.0));
                self.settle = 2;
            }
            !q.lines.is_empty()
        });
        self.layer.set_visible(any);
        if !any {
            self.at = None;
            self.fit = 0;
            self.taken_t = 0.0;
            self.wider_wait = WIDER_SECS.0;
            return;
        }
        // It keeps out of the display's plan of the HUD (layer 100 and up) and takes the UI scale
        // itself, so that it can go where there is room.
        let scale = super::display::ui_scale();
        if (self.col.get_scale().x - scale).abs() > 1e-3 {
            self.col.set_scale(Vector2::new(scale, scale));
        }
        // (Wrapped lines know their height only after a layout pass: every frame.)
        let h = self.col.get_combined_minimum_size().y;
        if self.col.get_size().y > h {
            self.col.set_size(Vector2::new(self.w, h));
        }
        let size = V2::new(self.w, h) * scale;
        if cover == Cover::Menu {
            // Over the menu's foot: the world goes on behind it.
            self.at = None;
            let at = Vector2::new((640.0 - size.x) / 2.0, 356.0 - size.y);
            self.put(at);
            return;
        }
        self.taken_t -= dt;
        if self.taken_t <= 0.0 {
            self.taken_t = 0.1;
            self.taken = super::display::drawn_pieces();
        }
        if self.settle > 0 {
            // (Its height is not known yet.)
            self.settle -= 1;
            if self.at.is_none() {
                self.layer.set_visible(false);
            }
            return;
        }
        let before = self.taken.len();
        self.taken.extend(player);
        if self.fit > 0 {
            self.wider_t -= dt;
            if self.wider_t <= 0.0 {
                self.wider_t = self.wider_wait;
                if let Some(fit) = self.wider(scale) {
                    // (It stays where it is until its new size is known.)
                    self.taken.truncate(before);
                    self.fit = fit;
                    self.settle = 3;
                    self.wider_wait = (self.wider_wait * 2.0).min(WIDER_SECS.1);
                    return;
                }
            }
        }
        let at = logic::place(size, &self.taken, self.at);
        self.taken.truncate(before);
        match at {
            Some(at) => {
                self.at = Some(at);
                self.put(Vector2::new(at.x, at.y));
            }
            // No room for it like this: narrower, then only the most important lines.
            None if self.fit + 1 < logic::FITS.len() => {
                self.fit += 1;
                self.settle = 2;
                self.wider_t = self.wider_wait;
                self.at = None;
                self.layer.set_visible(false);
            }
            // The view is full (a menu of its own kind): the very bottom.
            None => self.put(Vector2::new((640.0 - size.x) / 2.0, 356.0 - size.y)),
        }
    }

    /// A better fit that would have room among the pieces on screen now.
    fn wider(&self, scale: f32) -> Option<usize> {
        let l = self.labels.first()?;
        let line = l.get_line_height() as f32 + 1.0;
        let widths = |n: usize| {
            QUEUE.with(|q| {
                let q = q.borrow();
                q.best(n)
                    .into_iter()
                    .map(|i| super::theme::text_width(l, &q.lines[i].text()) + 10.0)
                    .collect()
            })
        };
        logic::wider(self.fit, widths, line, scale, &self.taken)
    }

    fn put(&mut self, at: Vector2) {
        if self.col.get_position() != at {
            self.col.set_position(at);
        }
    }

    pub fn free(&mut self) {
        clear();
        self.layer.queue_free();
    }
}
