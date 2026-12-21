//! Placeholder world visuals for loot, chests and checkpoint shrines (Polygon2D shapes, coloured
//! by rarity). Real sprites can replace these later (`assets/vfx/loot_glow.png` etc.).

use coop_protocol::Rarity;
use godot::classes::{Label, Node2D, Polygon2D};
use godot::prelude::*;

use super::{rect_points, theme};
use crate::logic::items::{Item, ItemKind};
use crate::logic::loot::Drop;

fn poly(points: &[(f32, f32)], color: Color) -> Gd<Polygon2D> {
    let mut p = Polygon2D::new_alloc();
    p.set_polygon(
        &points
            .iter()
            .map(|&(x, y)| Vector2::new(x, y))
            .collect::<PackedVector2Array>(),
    );
    p.set_color(color);
    p
}

fn rect(r: [f32; 4], color: Color) -> Gd<Polygon2D> {
    let mut p = Polygon2D::new_alloc();
    p.set_polygon(&rect_points(r));
    p.set_color(color);
    p
}

/// Visual for a drop lying in the world. Origin = bottom centre.
pub fn pickup_visual(drop: &Drop) -> Gd<Node2D> {
    let mut root = Node2D::new_alloc();
    root.set_z_index(5);
    match drop {
        Drop::Coins(n) => {
            let size = if *n >= 10 { 3.5 } else { 2.5 };
            root.add_child(&poly(
                &[
                    (0.0, -2.0 * size),
                    (size, -size),
                    (0.0, 0.0),
                    (-size, -size),
                ],
                theme::COL_COIN,
            ));
            root.add_child(&rect([-0.5, -1.6 * size, 1.0, 1.0], Color::WHITE));
        }
        Drop::Item(item) => item_visual(&mut root, item),
    }
    root
}

fn item_visual(root: &mut Gd<Node2D>, item: &Item) {
    let color = theme::rarity_color(item.rarity);
    let kind = item.def().map(|d| d.kind);
    // Light beam for rare and better, so good loot reads from across the screen.
    if item.rarity >= Rarity::Rare {
        let mut beam = rect([-2.0, -46.0, 4.0, 44.0], color);
        beam.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.35));
        beam.set_name("Beam");
        root.add_child(&beam);
    }
    match kind {
        Some(ItemKind::Potion(_)) => {
            root.add_child(&rect(
                [-2.5, -6.0, 5.0, 6.0],
                Color::from_rgb(0.85, 0.2, 0.25),
            ));
            root.add_child(&rect(
                [-1.0, -8.0, 2.0, 2.0],
                Color::from_rgb(0.7, 0.6, 0.5),
            ));
        }
        Some(ItemKind::Material) => {
            root.add_child(&poly(
                &[(-3.0, 0.0), (-2.0, -4.0), (2.0, -5.0), (3.0, 0.0)],
                Color::from_rgb(0.65, 0.6, 0.55),
            ));
        }
        _ => {
            // Equipment: a framed bag in rarity colour.
            root.add_child(&rect(
                [-4.0, -8.0, 8.0, 8.0],
                Color::from_rgb(0.1, 0.1, 0.12),
            ));
            root.add_child(&rect([-3.0, -7.0, 6.0, 6.0], color));
            root.add_child(&rect([-1.0, -9.0, 2.0, 2.0], color));
        }
    }
}

/// Animates a pickup (bob when resting, beam pulse).
pub fn animate_pickup(node: &mut Gd<Node2D>, age: f32, grounded: bool) {
    let bob = if grounded {
        (age * 4.0).sin() * 1.0
    } else {
        0.0
    };
    for i in 0..node.get_child_count() {
        if let Some(mut c) = node.get_child(i).and_then(|c| c.try_cast::<Node2D>().ok()) {
            if c.get_name() == "Beam" {
                let a = 0.25 + 0.15 * (age * 3.0).sin();
                c.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
            } else {
                c.set_position(Vector2::new(0.0, bob.round()));
            }
        }
    }
}

/// Treasure chest; origin = bottom centre. Returns (root, lid, prompt label).
pub fn chest_visual() -> (Gd<Node2D>, Gd<Node2D>, Gd<Label>) {
    let mut root = Node2D::new_alloc();
    root.set_z_index(-1);
    root.add_child(&rect(
        [-8.0, -10.0, 16.0, 10.0],
        Color::from_rgb(0.45, 0.28, 0.14),
    ));
    root.add_child(&rect(
        [-8.0, -10.0, 16.0, 1.0],
        Color::from_rgb(0.3, 0.18, 0.08),
    ));
    root.add_child(&rect([-1.0, -8.0, 2.0, 3.0], theme::COL_COIN));
    let mut lid = Node2D::new_alloc();
    lid.add_child(&rect(
        [-8.0, -14.0, 16.0, 4.0],
        Color::from_rgb(0.55, 0.35, 0.18),
    ));
    lid.add_child(&rect([-8.0, -11.0, 16.0, 1.0], theme::COL_COIN));
    root.add_child(&lid);
    let mut prompt = Label::new_alloc();
    prompt.set_text("^ open");
    prompt.add_theme_font_size_override("font_size", 8);
    prompt.add_theme_color_override("font_color", theme::COL_ACCENT);
    prompt.set_position(Vector2::new(-15.0, -28.0));
    prompt.set_visible(false);
    root.add_child(&prompt);
    (root, lid, prompt)
}

pub fn set_chest_open(lid: &mut Gd<Node2D>, open: bool) {
    if open {
        lid.set_position(Vector2::new(-6.0, -4.0));
        lid.set_rotation(-0.6);
        lid.set_modulate(Color::from_rgb(0.7, 0.7, 0.7));
    }
}

/// Checkpoint shrine; returns (root, flame).
pub fn shrine_visual() -> (Gd<Node2D>, Gd<Node2D>) {
    let mut root = Node2D::new_alloc();
    root.set_z_index(-1);
    root.add_child(&rect(
        [-5.0, -4.0, 10.0, 4.0],
        Color::from_rgb(0.4, 0.42, 0.5),
    ));
    root.add_child(&rect(
        [-3.0, -20.0, 6.0, 16.0],
        Color::from_rgb(0.5, 0.52, 0.6),
    ));
    root.add_child(&rect(
        [-5.0, -22.0, 10.0, 2.0],
        Color::from_rgb(0.4, 0.42, 0.5),
    ));
    let mut flame = Node2D::new_alloc();
    flame.add_child(&poly(
        &[(0.0, -32.0), (3.0, -25.0), (0.0, -22.0), (-3.0, -25.0)],
        Color::from_rgb(0.4, 0.8, 1.0),
    ));
    flame.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, 0.2));
    root.add_child(&flame);
    (root, flame)
}

pub fn set_shrine_lit(flame: &mut Gd<Node2D>, lit: bool, t: f32) {
    let a = if lit {
        0.8 + 0.2 * (t * 6.0).sin()
    } else {
        0.2
    };
    flame.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
}
