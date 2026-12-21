//! Placeholder world visuals for loot pickups (Polygon2D shapes, coloured by rarity).
//! Real sprites can replace these later (`assets/vfx/loot_glow.png` etc.). Chests and shrines
//! are sprite props (`nodes/props.rs`).

use coop_protocol::Rarity;
use godot::classes::{Node2D, Polygon2D};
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
    // Loot glints in the dark (emissive under the lighting model).
    root.set_material(&super::lighting::unshaded_material());
    super::fx::inherit_material(&root.clone().upcast());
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
                let a = 0.45 + 0.15 * (age * 3.0).sin();
                c.set_modulate(Color::from_rgba(1.0, 1.0, 1.0, a));
            } else {
                c.set_position(Vector2::new(0.0, bob.round()));
            }
        }
    }
}
