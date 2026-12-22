//! A row of small marks at the feet of a mini-boss: how many blows its own thing still takes, and how
//! many have landed. Filled and hollow, so the colour isn't the only signal.

use godot::classes::{Node2D, Polygon2D};
use godot::prelude::*;

pub struct Pips {
    root: Gd<Node2D>,
    /// Outline and heart of each.
    marks: Vec<[Gd<Polygon2D>; 2]>,
}

fn diamond(r: f32) -> PackedVector2Array {
    PackedVector2Array::from([
        Vector2::new(0.0, -r),
        Vector2::new(r, 0.0),
        Vector2::new(0.0, r),
        Vector2::new(-r, 0.0),
    ])
}

const DARK: Color = Color::from_rgb(0.1, 0.07, 0.12);
const HOLLOW: Color = Color::from_rgb(0.62, 0.56, 0.58);
const FILLED: Color = Color::from_rgb(1.0, 0.85, 0.4);

impl Pips {
    pub fn new(parent: &mut Gd<Node2D>, n: u8) -> Self {
        let mut root = Node2D::new_alloc();
        root.set_position(Vector2::new(0.0, 7.0));
        root.set_material(&crate::nodes::lighting::unshaded_material());
        root.set_z_index(5);
        root.set_visible(false);
        parent.add_child(&root);
        let gap = if n > 6 { 7.0 } else { 9.0 };
        let marks = (0..n)
            .map(|i| {
                let x = (f32::from(i) - f32::from(n - 1) / 2.0) * gap;
                [4.0, 2.5].map(|r| {
                    let mut p = Polygon2D::new_alloc();
                    p.set_polygon(&diamond(r));
                    p.set_position(Vector2::new(x, 0.0));
                    p.set_use_parent_material(true);
                    p.set_color(DARK);
                    root.add_child(&p);
                    p
                })
            })
            .collect();
        Self { root, marks }
    }

    /// `landed` of them are filled; `None`: they don't show.
    pub fn show(&mut self, landed: Option<u8>) {
        self.root.set_visible(landed.is_some());
        for (i, [_, heart]) in self.marks.iter_mut().enumerate() {
            let on = landed.is_some_and(|n| i < usize::from(n));
            heart.set_color(if on { FILLED } else { HOLLOW });
        }
    }
}
