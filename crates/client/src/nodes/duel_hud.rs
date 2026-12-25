//! The strip of a friendly duel at the top of the view: both lights, the rounds won, and a line that
//! says what is going on. A light has a look of its own (pale lilac, notched like a candle clock),
//! so that nobody takes it for health; in a duel to hits it is twelve flames.

use godot::classes::VBoxContainer;
use godot::classes::box_container::AlignmentMode;
use godot::classes::control::{LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::text_server::{AutowrapMode, OverrunBehavior};
use godot::classes::{CanvasLayer, Control, HBoxContainer, IControl, Label, PanelContainer};
use godot::global::HorizontalAlignment;
use godot::prelude::*;

use super::{display, theme};
use crate::logic::duel::{FULL, HITS, halves_left};

/// Of a light that is left, and the place of one that is gone.
pub const COL_LIGHT: Color = Color::from_rgb(0.80, 0.76, 1.0);
pub const COL_SPENT: Color = Color::from_rgb(0.24, 0.20, 0.34);

const W: f32 = 268.0;
const BAR: Vector2 = Vector2::new(62.0, 9.0);
const SCORE_W: f32 = 30.0;
const NAME_W: f32 = 58.0;
/// The strip's place at 100 %: under the tracker of an event.
const Y: f32 = 30.0;

/// One of the two, as the strip shows them.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Side {
    pub name: String,
    pub light: u16,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct View {
    pub left: Side,
    pub right: Side,
    pub hits: bool,
    pub score: String,
    pub line: String,
    /// The line is a warning.
    pub warn: bool,
}

#[derive(GodotClass)]
#[class(base = Control, init)]
pub struct DuelLight {
    base: Base<Control>,
    light: u16,
    hits: bool,
    /// It burns down towards the names' side.
    mirrored: bool,
    w: f32,
}

#[godot_api]
impl IControl for DuelLight {
    fn draw(&mut self) {
        let (light, hits, mirrored, full_w) = (self.light, self.hits, self.mirrored, self.w);
        let mut b = self.base_mut();
        let mut rect = |x: f32, y: f32, w: f32, h: f32, c: Color| {
            let x = if mirrored { full_w - x - w } else { x };
            b.draw_rect_ex(Rect2::new(Vector2::new(x, y), Vector2::new(w, h)), c)
                .filled(true)
                .done();
        };
        if hits {
            // A row of flames; one half gone burns low, one that is out leaves its dark wick, so the
            // count reads without colour.
            let left = halves_left(light);
            let step = ((full_w - 2.0) / f32::from(HITS)).floor();
            let w = step - 1.0;
            // (Two, three or four px wide: the tip stands left, in the middle, or is two wide.)
            let (dx, tip) = match w {
                ..3.0 => (0.0, 1.0),
                ..4.0 => (1.0, 1.0),
                _ => (1.0, 2.0),
            };
            rect(
                0.0,
                0.0,
                step * f32::from(HITS) + 1.0,
                BAR.y,
                theme::COL_PIT,
            );
            for i in 0..HITS {
                let x = 1.0 + f32::from(i) * step;
                if i * 2 < left {
                    let y = if i * 2 + 1 < left { 0.0 } else { 4.0 };
                    rect(x + dx, y, tip, 2.0, COL_LIGHT);
                    rect(x, y + 2.0, w, 6.0 - y, COL_LIGHT);
                    rect(
                        x + 1.0,
                        y.max(1.0) + 3.0,
                        tip,
                        4.0 - y / 2.0,
                        theme::COL_HOT,
                    );
                } else {
                    rect(x + dx, 6.0, tip, 2.0, COL_SPENT);
                }
            }
            return;
        }
        rect(0.0, 0.0, full_w, BAR.y, theme::COL_PIT);
        rect(1.0, 1.0, full_w - 2.0, BAR.y - 2.0, COL_SPENT);
        let full = full_w - 2.0;
        let w = (full * f32::from(light.min(FULL)) / f32::from(FULL)).ceil();
        rect(1.0, 1.0, w, BAR.y - 2.0, COL_LIGHT);
        rect(1.0, 1.0, w, 2.0, Color::WHITE);
        // Notches at the quarters.
        for i in 1..4u16 {
            let x = 1.0 + (full * f32::from(i) / 4.0).round();
            rect(x, 5.0, 1.0, 3.0, theme::COL_PIT);
        }
    }
}

pub struct DuelHud {
    root: Gd<Control>,
    panel: Gd<PanelContainer>,
    /// The lights stand in the names' row, or in one of their own where the strip is narrow.
    rows: [Gd<HBoxContainer>; 2],
    width: f32,
    names: [Gd<Label>; 2],
    lights: [Gd<DuelLight>; 2],
    score: Gd<Label>,
    line: Gd<Label>,
    view: Option<View>,
}

fn label(text: &str, align: HorizontalAlignment) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.set_horizontal_alignment(align);
    theme::text_shadow(&mut l);
    l
}

impl DuelHud {
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let mut root = Control::new_alloc();
        root.set_name("DuelHud");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::IGNORE);
        root.set_visible(false);
        theme::apply(&mut root);
        let mut panel = PanelContainer::new_alloc();
        panel.set_theme_type_variation("HudPanel");
        panel.set_mouse_filter(MouseFilter::IGNORE);
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 1);
        let mut row = HBoxContainer::new_alloc();
        row.add_theme_constant_override("separation", 4);
        let name = |align| {
            let mut l = label("", align);
            l.set_h_size_flags(SizeFlags::EXPAND_FILL);
            l.set_text_overrun_behavior(OverrunBehavior::TRIM_CHAR);
            l
        };
        let light = |mirrored| {
            let mut c = DuelLight::new_alloc();
            c.set_v_size_flags(SizeFlags::SHRINK_CENTER);
            c.set_mouse_filter(MouseFilter::IGNORE);
            c.bind_mut().mirrored = mirrored;
            c
        };
        let names = [
            name(HorizontalAlignment::RIGHT),
            name(HorizontalAlignment::LEFT),
        ];
        // (Both burn away from the score in the middle.)
        let lights = [light(true), light(false)];
        let mut score = label("", HorizontalAlignment::CENTER);
        score.add_theme_color_override("font_color", theme::COL_ACCENT);
        row.add_child(&names[0]);
        row.add_child(&score);
        row.add_child(&names[1]);
        let mut low = HBoxContainer::new_alloc();
        low.add_theme_constant_override("separation", 4);
        low.set_alignment(AlignmentMode::CENTER);
        row.add_child(&lights[0]);
        row.add_child(&lights[1]);
        let mut line = label("", HorizontalAlignment::CENTER);
        line.set_autowrap_mode(AutowrapMode::WORD_SMART);
        col.add_child(&row);
        col.add_child(&low);
        col.add_child(&line);
        panel.add_child(&col);
        root.add_child(&panel);
        layer.add_child(&root);
        Self {
            root,
            panel,
            rows: [row, low],
            width: 0.0,
            names,
            lights,
            score,
            line,
            view: None,
        }
    }

    pub fn shown(&self) -> bool {
        self.view.is_some()
    }

    /// The bottom edge of the strip, while it is up (the toasts go under it).
    pub fn bottom(&self) -> Option<f32> {
        self.shown()
            .then(|| self.panel.get_position().y + self.panel.get_combined_minimum_size().y)
    }

    /// `None` hides it. `under`: the bottom edge of a tracker at the top.
    pub fn set(&mut self, v: Option<View>, under: Option<f32>) {
        if v.is_some() {
            self.place(under);
        }
        if self.view == v {
            return;
        }
        self.root.set_visible(v.is_some());
        if let Some(v) = &v {
            for (i, side) in [&v.left, &v.right].into_iter().enumerate() {
                let l = &mut self.names[i];
                let text = cut(l, &side.name, l.get_custom_minimum_size().x);
                l.set_text(&text);
                let l = &mut self.lights[i];
                {
                    let mut b = l.bind_mut();
                    (b.light, b.hits) = (side.light, v.hits);
                }
                l.queue_redraw();
            }
            self.score.set_text(&v.score);
            self.line.set_text(&v.line);
            self.line.add_theme_color_override(
                "font_color",
                if v.warn { theme::bad() } else { theme::text() },
            );
        }
        self.view = v;
    }

    /// In the middle at the top; above 100 % in the lane between the grown player frame and the party
    /// list, where the lights go under the names.
    fn place(&mut self, under: Option<f32>) {
        let grown = display::ui_scale() > 1.0;
        let w = if grown {
            display::place_in_lane(&mut self.panel, under.map_or(4.0, |y| y + 2.0))
        } else {
            let mut c = self.panel.clone().upcast();
            display::unhang(&mut c);
            display::hang(&mut c, false);
            let y = under.map_or(Y, |y| Y.max(y + 2.0));
            self.panel.set_position(Vector2::new(320.0 - W / 2.0, y));
            W
        };
        if self.width == w {
            return;
        }
        self.width = w;
        // (The names are cut anew.)
        self.view = None;
        self.panel.set_custom_minimum_size(Vector2::new(w, 0.0));
        let inner = w - 8.0;
        let (bar, name) = if grown {
            let half = ((inner - 4.0) / 2.0).floor();
            (half.min(BAR.x), ((inner - 8.0 - SCORE_W) / 2.0).floor())
        } else {
            (BAR.x, NAME_W)
        };
        self.score
            .set_custom_minimum_size(Vector2::new(SCORE_W, 12.0));
        self.line.set_custom_minimum_size(Vector2::new(inner, 12.0));
        self.rows[1].set_visible(grown);
        for i in 0..2 {
            self.names[i].set_custom_minimum_size(Vector2::new(name, 12.0));
            let l = &mut self.lights[i];
            l.bind_mut().w = bar;
            l.set_custom_minimum_size(Vector2::new(bar, BAR.y));
            l.reparent(&self.rows[usize::from(grown)]);
        }
        if !grown {
            // Name, light, score, light, name.
            self.rows[0].move_child(&self.lights[0], 1);
            self.rows[0].move_child(&self.lights[1], 3);
        }
        self.panel.reset_size();
    }
}

/// `text` as far as it fits into `room` px (a `~` marks the cut).
fn cut(l: &Gd<Label>, text: &str, room: f32) -> String {
    if theme::text_width(l, text) <= room {
        return text.to_owned();
    }
    let mut head = text.to_owned();
    while head.pop().is_some() {
        let s = format!("{head}~");
        if theme::text_width(l, &s) <= room {
            return s;
        }
    }
    String::new()
}
