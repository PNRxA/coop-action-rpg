//! The strip of a friendly duel at the top of the view: both lights, the rounds won, and a line that
//! says what is going on. A light has a look of its own (pale lilac, notched like a candle clock),
//! so that nobody takes it for health; in a duel to hits it is five flames.

use godot::classes::control::{LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::{CanvasLayer, Control, HBoxContainer, IControl, Label, PanelContainer};
use godot::classes::{VBoxContainer, text_server::OverrunBehavior};
use godot::global::HorizontalAlignment;
use godot::prelude::*;

use super::theme;
use crate::logic::duel::{FULL, HITS, hits_left};

/// Of a light that is left, and the place of one that is gone.
pub const COL_LIGHT: Color = Color::from_rgb(0.80, 0.76, 1.0);
pub const COL_SPENT: Color = Color::from_rgb(0.24, 0.20, 0.34);

const W: f32 = 268.0;
const BAR: Vector2 = Vector2::new(62.0, 9.0);
const NAME_W: f32 = 58.0;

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
}

#[godot_api]
impl IControl for DuelLight {
    fn draw(&mut self) {
        let (light, hits, mirrored) = (self.light, self.hits, self.mirrored);
        let mut b = self.base_mut();
        let mut rect = |x: f32, y: f32, w: f32, h: f32, c: Color| {
            let x = if mirrored { BAR.x - x - w } else { x };
            b.draw_rect_ex(Rect2::new(Vector2::new(x, y), Vector2::new(w, h)), c)
                .filled(true)
                .done();
        };
        if hits {
            // Five flames; what is gone keeps its dark wick, so the count reads without colour.
            let left = hits_left(light);
            for i in 0..HITS {
                let x = 3.0 + f32::from(i) * 12.0;
                if i < left {
                    rect(x, 1.0, 8.0, 8.0, theme::COL_PIT);
                    rect(x + 3.0, 0.0, 2.0, 1.0, COL_LIGHT);
                    rect(x + 2.0, 1.0, 4.0, 2.0, COL_LIGHT);
                    rect(x + 1.0, 3.0, 6.0, 4.0, COL_LIGHT);
                    rect(x + 2.0, 7.0, 4.0, 1.0, COL_LIGHT);
                    rect(x + 3.0, 4.0, 2.0, 3.0, theme::COL_HOT);
                } else {
                    rect(x + 1.0, 4.0, 6.0, 4.0, theme::COL_PIT);
                    rect(x + 3.0, 5.0, 2.0, 2.0, COL_SPENT);
                }
            }
            return;
        }
        rect(0.0, 0.0, BAR.x, BAR.y, theme::COL_PIT);
        rect(1.0, 1.0, BAR.x - 2.0, BAR.y - 2.0, COL_SPENT);
        let full = BAR.x - 2.0;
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
        panel.set_custom_minimum_size(Vector2::new(W, 0.0));
        panel.set_position(Vector2::new(320.0 - W / 2.0, 30.0));
        panel.set_mouse_filter(MouseFilter::IGNORE);
        super::display::hang(&mut panel.clone().upcast(), false);
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 1);
        let mut row = HBoxContainer::new_alloc();
        row.add_theme_constant_override("separation", 4);
        let name = |align| {
            let mut l = label("", align);
            l.set_custom_minimum_size(Vector2::new(NAME_W, 12.0));
            l.set_h_size_flags(SizeFlags::EXPAND_FILL);
            l.set_text_overrun_behavior(OverrunBehavior::TRIM_ELLIPSIS);
            l
        };
        let light = |mirrored| {
            let mut c = DuelLight::new_alloc();
            c.set_custom_minimum_size(BAR);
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
        score.set_custom_minimum_size(Vector2::new(30.0, 12.0));
        score.add_theme_color_override("font_color", theme::COL_ACCENT);
        row.add_child(&names[0]);
        row.add_child(&lights[0]);
        row.add_child(&score);
        row.add_child(&lights[1]);
        row.add_child(&names[1]);
        let mut line = label("", HorizontalAlignment::CENTER);
        line.set_custom_minimum_size(Vector2::new(W - 8.0, 12.0));
        col.add_child(&row);
        col.add_child(&line);
        panel.add_child(&col);
        root.add_child(&panel);
        layer.add_child(&root);
        Self {
            root,
            panel,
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

    /// `None` hides it.
    pub fn set(&mut self, v: Option<View>) {
        if self.view == v {
            return;
        }
        self.root.set_visible(v.is_some());
        if let Some(v) = &v {
            // (Grown it would reach the player frame: under that.)
            let y = if super::display::ui_scale() > 1.0 {
                50.0
            } else {
                30.0
            };
            self.panel.set_position(Vector2::new(320.0 - W / 2.0, y));
            for (i, side) in [&v.left, &v.right].into_iter().enumerate() {
                self.names[i].set_text(&side.name);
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
}
