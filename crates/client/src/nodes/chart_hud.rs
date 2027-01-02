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
/// How far the coins reach that stand over it, and the quiver if there is one (at 100 %).
const OVER: [f32; 2] = [62.0, 75.0];
/// Half the picture's pixels: whole ones from a window of 1280 x 720 on.
const SIZE: Vector2 = Vector2::new(sketch::WIDTH as f32 / 2.0, sketch::HEIGHT as f32 / 2.0);

/// The lowest it may reach: under it is the feed.
const BOTTOM: f32 = 246.0;
/// How wide the words may run, the narrowest first that leaves them room.
const WIDTHS: [f32; 3] = [SIZE.x, 190.0, 260.0];

/// What it shows.
#[derive(Clone, PartialEq, Default)]
pub struct ChartView {
    /// Number of the chart: another one, another picture.
    pub id: u32,
    pub title: String,
    pub lines: Vec<String>,
    /// Keys, in a line of their own.
    pub keys: String,
    /// Where the words are to be read if there is no room for them here (large text).
    pub elsewhere: String,
    /// Of the settings (`prefs::epoch`): with another text size the words are laid out anew.
    pub epoch: u32,
    /// A quiver (or a focus' light) stands under the coins.
    pub quiver: bool,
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
    /// A window lies over the HUD.
    covered: bool,
    /// Out of the way of a fight.
    aside: bool,
    /// Ticks left in which the strip is fitted to its new words.
    settling: u8,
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
            covered: false,
            aside: false,
            settling: 0,
        }
    }

    /// `None` puts it away. `picture`: if it is another chart than before ([`Self::picture_of`]).
    pub fn show(&mut self, v: Option<ChartView>, picture: Option<Gd<Texture2D>>) {
        if self.shown == v {
            // (The strip is as high as its words a frame after they are written.)
            if self.settling > 0 {
                self.settling -= 1;
                self.panel.reset_size();
            }
            return;
        }
        self.settling = 3;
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
        self.fit(&v);
        for (l, c) in [
            (&mut self.text, theme::text()),
            (&mut self.keys, theme::dim()),
        ] {
            l.add_theme_color_override("font_color", c);
        }
        // (A shorter text: the strip shrinks with it.)
        self.panel.reset_size();
        self.shown = Some(v);
        self.look();
    }

    fn look(&mut self) {
        self.root
            .set_visible(self.shown.is_some() && !self.covered && !self.aside);
    }

    /// A window or a dialogue is open: out of sight meanwhile.
    pub fn set_covered(&mut self, on: bool) {
        if on != self.covered {
            self.covered = on;
            self.look();
        }
    }

    /// A fight is on: out of sight until it is over.
    pub fn set_aside(&mut self, on: bool) {
        if on != self.aside {
            self.aside = on;
            godot_print!(
                "[chart] {}",
                if on {
                    "out of the way of a fight"
                } else {
                    "back"
                }
            );
            self.look();
        }
    }

    /// Writes the words as narrow as they fit over the feed. With large text a long riddle may not fit at
    /// all: then it says where to read it.
    fn fit(&mut self, v: &ChartView) {
        let words = v.lines.join("\n");
        let height = |l: &Gd<Label>, text: &str, w: f32| {
            let size = l.get_theme_font_size("font_size");
            let font = l.get_theme_font("font");
            let h = font.map_or(0.0, |f| {
                f.get_multiline_string_size_ex(text)
                    .width(w)
                    .font_size(size)
                    .done()
                    .y
            });
            // (One pixel between the lines.)
            h + h / size.max(1) as f32
        };
        // (At a larger UI scale what stands over it reaches further down than it hangs. Then it hangs lower, and
        // keeps its size, or there would be no room for it at all.)
        let grown = super::display::stays_small(&mut self.panel.clone().upcast());
        let y = POS.y.max(OVER[usize::from(v.quiver)] * grown);
        self.panel.set_position(Vector2::new(POS.x, y));
        let room = BOTTOM - y - SIZE.y - 8.0;
        let all = |w: f32| {
            let (t, k) = (
                height(&self.text, &words, w),
                height(&self.keys, &v.keys, w),
            );
            height(&self.title, &v.title, w) + t + k
        };
        let w = WIDTHS.into_iter().find(|w| all(*w) <= room);
        let text = if w.is_some() {
            words
        } else {
            v.elsewhere.clone()
        };
        let w = w.unwrap_or(WIDTHS[1]);
        for l in [&mut self.title, &mut self.text, &mut self.keys] {
            l.set_custom_minimum_size(Vector2::new(w, 0.0));
        }
        self.text.set_text(&text);
        self.keys.set_text(&v.keys);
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
