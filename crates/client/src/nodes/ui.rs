//! Small helpers for building UI in code (keeps placeholder screens free of hand-written .tscn).

use godot::classes::control::{LayoutPreset, SizeFlags};
use godot::classes::{
    Button, CenterContainer, CheckBox, Control, HBoxContainer, Label, LineEdit, PanelContainer,
    StyleBoxEmpty, VBoxContainer,
};
use godot::prelude::*;

pub const FONT: i32 = 10;

pub fn label(text: &str, size: i32) -> Gd<Label> {
    let mut l = Label::new_alloc();
    l.set_text(text);
    l.add_theme_font_size_override("font_size", size);
    l
}

pub fn button(text: &str) -> Gd<Button> {
    let mut b = Button::new_alloc();
    b.set_text(text);
    b.add_theme_font_size_override("font_size", FONT);
    add_sounds(&b);
    b
}

/// A box to tick: a line of text, not a button on a lip.
pub fn check(text: &str, on: bool) -> Gd<CheckBox> {
    let mut c = CheckBox::new_alloc();
    c.set_text(text);
    c.add_theme_font_size_override("font_size", FONT);
    let bare = StyleBoxEmpty::new_gd();
    for state in ["normal", "hover", "pressed", "hover_pressed", "disabled"] {
        c.add_theme_stylebox_override(state, &bare);
    }
    c.set_pressed(on);
    add_sounds(&c.clone().upcast());
    c
}

/// UI sounds for a button: confirm on press, a tick when hovered/focused.
pub fn add_sounds(b: &Gd<Button>) {
    b.signals()
        .pressed()
        .connect(|| super::audio::play(crate::logic::audio::ev::UI_CONFIRM));
    b.signals()
        .mouse_entered()
        .connect(|| super::audio::play(crate::logic::audio::ev::UI_MOVE));
    b.signals()
        .focus_entered()
        .connect(|| super::audio::play(crate::logic::audio::ev::UI_MOVE));
}

pub fn line_edit(text: &str, placeholder: &str) -> Gd<LineEdit> {
    let mut e = LineEdit::new_alloc();
    e.set_text(text);
    e.set_placeholder(placeholder);
    e.add_theme_font_size_override("font_size", FONT);
    e.set_custom_minimum_size(Vector2::new(200.0, 0.0));
    e
}

pub fn hbox() -> Gd<HBoxContainer> {
    let mut h = HBoxContainer::new_alloc();
    h.add_theme_constant_override("separation", 4);
    h
}

/// Full-screen root with a centred panel; returns (root, column to fill).
pub fn centered_panel() -> (Gd<Control>, Gd<VBoxContainer>) {
    let mut root = Control::new_alloc();
    root.set_anchors_preset(LayoutPreset::FULL_RECT);
    let mut center = CenterContainer::new_alloc();
    center.set_anchors_preset(LayoutPreset::FULL_RECT);
    let mut panel = PanelContainer::new_alloc();
    let mut col = VBoxContainer::new_alloc();
    col.add_theme_constant_override("separation", 4);
    col.set_h_size_flags(SizeFlags::EXPAND_FILL);
    panel.add_child(&col);
    center.add_child(&panel);
    root.add_child(&center);
    (root, col)
}

/// Labelled row: `[caption] [widget]`.
pub fn row<T: Inherits<Control> + Inherits<Node>>(
    caption: &str,
    widget: &Gd<T>,
) -> Gd<HBoxContainer> {
    let mut h = hbox();
    let mut l = label(caption, FONT);
    l.set_custom_minimum_size(Vector2::new(70.0, 0.0));
    h.add_child(&l);
    h.add_child(widget);
    h
}
