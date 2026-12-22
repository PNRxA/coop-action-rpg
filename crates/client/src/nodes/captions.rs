//! Sound captions on screen (Settings -> Access -> Sound captions; `logic/captions.rs` says
//! which sounds have one): up to three subtitle lines, low in the middle of the view above
//! the hint card's place, each for a few seconds, with `<` / `>` when the sound is off to
//! one side. Body text (the larger font with Settings -> Access -> Text size).

use std::cell::RefCell;

use godot::classes::control::MouseFilter;
use godot::classes::{CanvasLayer, Control, Label, VBoxContainer};
use godot::prelude::*;

use crate::logic::captions::{MAX_LINES, SECS, caption, side, telegraph};
use crate::logic::math::V2;

struct Line {
    text: String,
    left: f32,
}

thread_local! {
    static QUEUE: RefCell<Vec<Line>> = const { RefCell::new(Vec::new()) };
    /// The view centre (world), for the side arrows.
    static VIEW: RefCell<V2> = const { RefCell::new(V2::new(0.0, 0.0)) };
}

/// Width of the caption column.
const W: f32 = 260.0;

fn push(text: String) {
    if !super::prefs::captions() {
        return;
    }
    godot_print!("[caption] {text}");
    QUEUE.with(|q| {
        let mut q = q.borrow_mut();
        // The same cue again refreshes its line instead of stacking.
        if let Some(l) = q.iter_mut().find(|l| l.text == text) {
            l.left = SECS;
            return;
        }
        q.push(Line { text, left: SECS });
        let n = q.len();
        if n > MAX_LINES {
            q.drain(..n - MAX_LINES);
        }
    });
}

/// A sound was played (`nodes::audio`): caption it if it is an important cue.
pub fn cue(event: &str, pos: Option<V2>) {
    let Some(text) = caption(event) else {
        return;
    };
    let dx = pos.map_or(0.0, |p| p.x - VIEW.with(|v| v.borrow().x));
    push(format!("{}{text}", side(dx)));
}

/// A boss winds up a move (`game/encounter.rs`).
pub fn boss_telegraph(boss: &str, attack: &str) {
    push(telegraph(boss, attack));
}

/// A teammate went down (`game/combat.rs`).
pub fn ally_down(name: &str) {
    push(format!("[{name} calls for help: down]"));
}

/// The camera's view centre, for the `<` / `>` arrows.
pub fn set_view(v: V2) {
    VIEW.with(|c| *c.borrow_mut() = v);
}

/// Drops every caption (session end, UI tour).
pub fn clear() {
    QUEUE.with(|q| q.borrow_mut().clear());
}

/// The caption strip (one per session, on its own canvas layer).
pub struct Captions {
    layer: Gd<CanvasLayer>,
    col: Gd<VBoxContainer>,
    labels: Vec<Gd<Label>>,
    shown: Vec<String>,
}

impl Captions {
    pub fn new(parent: &mut Gd<Node>) -> Self {
        let mut layer = CanvasLayer::new_alloc();
        layer.set_name("Captions");
        layer.set_layer(9);
        let mut root = Control::new_alloc();
        root.set_mouse_filter(MouseFilter::IGNORE);
        root.set_size(Vector2::new(640.0, 360.0));
        super::theme::apply(&mut root);
        let mut col = VBoxContainer::new_alloc();
        col.set_name("CaptionLines");
        col.set_mouse_filter(MouseFilter::IGNORE);
        col.set_alignment(godot::classes::box_container::AlignmentMode::END);
        col.add_theme_constant_override("separation", 1);
        // Bottom of the column at y = 226: above the hint card and the interaction prompt.
        col.set_position(Vector2::new((640.0 - W) / 2.0, 226.0));
        col.set_size(Vector2::new(W, 0.0));
        root.add_child(&col);
        layer.add_child(&root);
        parent.add_child(&layer);
        Self {
            layer,
            col,
            labels: Vec::new(),
            shown: Vec::new(),
        }
    }

    /// Per frame: ages the lines and rebuilds the column when they change.
    pub fn tick(&mut self, dt: f32, hidden: bool) {
        let lines: Vec<String> = QUEUE.with(|q| {
            let mut q = q.borrow_mut();
            for l in q.iter_mut() {
                l.left -= dt;
            }
            q.retain(|l| l.left > 0.0);
            q.iter().map(|l| l.text.clone()).collect()
        });
        self.layer.set_visible(!hidden && !lines.is_empty());
        // Grow upwards from the fixed bottom (wrapped lines know their height only after a
        // layout pass, so this runs every frame).
        let h = self.col.get_combined_minimum_size().y;
        let want = Vector2::new((640.0 - W) / 2.0, 226.0 - h);
        if self.col.get_position() != want {
            self.col.set_position(want);
        }
        if lines == self.shown {
            return;
        }
        for mut l in self.labels.drain(..) {
            l.queue_free();
        }
        for text in &lines {
            let mut l = Label::new_alloc();
            l.set_text(text);
            l.set_theme_type_variation("FeedLabel");
            l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
            l.set_autowrap_mode(godot::classes::text_server::AutowrapMode::WORD_SMART);
            l.set_custom_minimum_size(Vector2::new(W, 0.0));
            l.add_theme_color_override("font_color", super::theme::COL_TEXT);
            l.set_mouse_filter(MouseFilter::IGNORE);
            self.col.add_child(&l);
            self.labels.push(l);
        }
        // Grow upwards from the fixed bottom.
        let h = self.col.get_combined_minimum_size().y;
        self.col
            .set_position(Vector2::new((640.0 - W) / 2.0, 226.0 - h));
        self.shown = lines;
    }

    pub fn free(&mut self) {
        clear();
        self.layer.queue_free();
    }
}
