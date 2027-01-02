//! The chart in hand, on the HUD: its picture, what stands on it, and what Up does meanwhile. It hangs where
//! the quest tracker does, which steps aside for it (docs/CHARTS.md#in-hand).

use godot::classes::control::{LayoutPreset, MouseFilter, SizeFlags};
use godot::classes::text_server::AutowrapMode;
use godot::classes::texture_rect::{ExpandMode, StretchMode};
use godot::classes::{
    CanvasLayer, Control, Label, PanelContainer, Texture2D, TextureRect, VBoxContainer,
};
use godot::prelude::*;

use super::theme;
use crate::logic::charts::sketch;

/// Under the quiver and the coins, like the tracker.
const POS: Vector2 = Vector2::new(6.0, 76.0);
/// Half the picture's pixels: whole ones from a window of 1280 x 720 on.
const SIZE: Vector2 = Vector2::new(sketch::WIDTH as f32 / 2.0, sketch::HEIGHT as f32 / 2.0);

/// What it shows.
#[derive(Clone, PartialEq, Default)]
pub struct ChartView {
    /// Number of the chart: another one, another picture.
    pub id: u32,
    pub title: String,
    pub lines: Vec<String>,
    /// Keys, in a line of their own.
    pub keys: String,
}

pub struct ChartHud {
    root: Gd<Control>,
    panel: Gd<PanelContainer>,
    picture: Gd<TextureRect>,
    title: Gd<Label>,
    text: Gd<Label>,
    keys: Gd<Label>,
    shown: Option<ChartView>,
    /// The chart whose picture it has.
    of: Option<u32>,
}

fn label(color: Color) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_theme_type_variation("BodyLabel");
    l.add_theme_font_size_override("font_size", theme::FONT_SMALL);
    l.add_theme_color_override("font_color", color);
    l.add_theme_constant_override("line_spacing", 1);
    theme::text_shadow(&mut l);
    l.set_autowrap_mode(AutowrapMode::WORD_SMART);
    l.set_custom_minimum_size(Vector2::new(SIZE.x, 0.0));
    l.set_mouse_filter(MouseFilter::IGNORE);
    l
}

impl ChartHud {
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let mut root = Control::new_alloc();
        root.set_name("ChartHud");
        root.set_anchors_preset(LayoutPreset::FULL_RECT);
        root.set_mouse_filter(MouseFilter::IGNORE);
        root.set_visible(false);
        theme::apply(&mut root);
        let mut panel = PanelContainer::new_alloc();
        panel.set_theme_type_variation("HudStrip");
        panel.set_position(POS);
        panel.set_mouse_filter(MouseFilter::IGNORE);
        let mut col = VBoxContainer::new_alloc();
        col.add_theme_constant_override("separation", 1);
        col.set_mouse_filter(MouseFilter::IGNORE);
        let title = label(theme::COL_ACCENT);
        let mut picture = TextureRect::new_alloc();
        picture.set_custom_minimum_size(SIZE);
        picture.set_expand_mode(ExpandMode::IGNORE_SIZE);
        picture.set_stretch_mode(StretchMode::SCALE);
        picture.set_h_size_flags(SizeFlags::SHRINK_CENTER);
        picture.set_texture_filter(godot::classes::canvas_item::TextureFilter::LINEAR);
        picture.set_mouse_filter(MouseFilter::IGNORE);
        let text = label(theme::text());
        let keys = label(theme::dim());
        col.add_child(&title);
        col.add_child(&picture);
        col.add_child(&text);
        col.add_child(&keys);
        panel.add_child(&col);
        root.add_child(&panel);
        super::display::yields(&mut panel.clone().upcast());
        layer.add_child(&root);
        Self {
            root,
            panel,
            picture,
            title,
            text,
            keys,
            shown: None,
            of: None,
        }
    }

    /// `None` puts it away. `picture`: if it is another chart than before ([`Self::picture_of`]).
    pub fn show(&mut self, v: Option<ChartView>, picture: Option<Gd<Texture2D>>) {
        if self.shown == v {
            return;
        }
        let Some(v) = v else {
            self.shown = None;
            self.root.set_visible(false);
            return;
        };
        if let Some(t) = picture {
            self.picture.set_texture(&t);
        }
        self.of = Some(v.id);
        self.title.set_text(&v.title);
        self.text.set_text(&v.lines.join("\n"));
        self.keys.set_text(&v.keys);
        for (l, c) in [
            (&mut self.text, theme::text()),
            (&mut self.keys, theme::dim()),
        ] {
            l.add_theme_color_override("font_color", c);
        }
        // (A shorter text: the strip shrinks with it.)
        self.panel.reset_size();
        self.root.set_visible(true);
        self.shown = Some(v);
    }

    pub fn picture_of(&self) -> Option<u32> {
        self.of
    }

    pub fn on_screen(&self) -> bool {
        self.root.is_visible()
    }

    pub fn free(&mut self) {
        if self.root.is_instance_valid() {
            self.root.queue_free();
        }
    }
}
