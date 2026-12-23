//! Loot lying in the world: spinning coins, potions, tied satchels (cloth and shape by rarity)
//! and a light pillar behind anything rare. Sheets: `props/coin_drop`, `props/potion_drop`,
//! `vfx/loot_drop`, `vfx/loot_beam`. Chests and shrines are props (`nodes/props.rs`).

use coop_protocol::Rarity;
use godot::classes::Node2D;
use godot::prelude::*;

use super::fx::LoopSprite;
use super::sheet_sprite::{PROPS_MANIFEST, SheetSprite};
use crate::logic::items::{Item, ItemKind, PotionEffect};
use crate::logic::loot::Drop;

/// Coins from this many on fall as a pair.
const MANY_COINS: u32 = 10;

/// The animated parts of a pickup.
#[derive(Default)]
pub struct PickupLook {
    /// Coins and potions (prop sheets), and where they rest.
    props: Vec<(SheetSprite, Vector2)>,
    item: Option<LoopSprite>,
    beam: Option<LoopSprite>,
}

impl PickupLook {
    /// Plays the sheets; a pickup at rest bobs by a pixel.
    pub fn advance(&mut self, dt: f32, age: f32, grounded: bool) {
        let bob = if grounded && !super::prefs::calm() {
            ((age * 4.0).sin()).round().min(0.0)
        } else {
            0.0
        };
        for (s, at) in &mut self.props {
            s.advance(dt);
            s.sprite.set_position(*at + Vector2::new(0.0, bob));
        }
        if let Some(i) = &mut self.item {
            i.advance(dt);
            i.sprite.set_position(Vector2::new(0.0, bob));
        }
        if let Some(b) = &mut self.beam {
            b.advance(dt);
        }
    }

    fn prop(&mut self, key: &str, anim: &str, at: Vector2) {
        if let Some(s) = SheetSprite::new(PROPS_MANIFEST, key, anim) {
            self.props.push((s, at));
        }
    }
}

fn rarity_row(r: Rarity) -> &'static str {
    match r {
        Rarity::Common => "common",
        Rarity::Uncommon => "uncommon",
        Rarity::Rare => "rare",
        Rarity::Epic => "epic",
        Rarity::Legendary => "legendary",
    }
}

/// Visual for a drop lying in the world. Origin = bottom centre.
pub fn pickup_visual(drop: &Drop) -> (Gd<Node2D>, PickupLook) {
    let mut root = Node2D::new_alloc();
    root.set_z_index(5);
    let mut look = PickupLook::default();
    match drop {
        Drop::Coins(n) => {
            if *n >= MANY_COINS {
                look.prop("coin_drop", "spin", Vector2::new(-5.0, 0.0));
            }
            look.prop("coin_drop", "spin", Vector2::ZERO);
            if let [_, (front, _)] = look.props.as_mut_slice() {
                front.advance(0.25);
            }
        }
        Drop::Item(item) => item_visual(&mut look, item),
    }
    for s in look
        .beam
        .iter()
        .map(|b| &b.sprite)
        .chain(look.props.iter().map(|(s, _)| &s.sprite))
        .chain(look.item.iter().map(|i| &i.sprite))
    {
        root.add_child(s);
    }
    // Loot glints in the dark (emissive under the lighting model).
    root.set_material(&super::lighting::unshaded_material());
    super::fx::inherit_material(&root.clone().upcast());
    (root, look)
}

fn item_visual(look: &mut PickupLook, item: &Item) {
    // Light pillar for rare and better, so good loot reads from across the screen.
    if item.rarity >= Rarity::Rare {
        look.beam = LoopSprite::new("loot_beam", rarity_row(item.rarity));
    }
    match item.def().map(|d| d.kind) {
        Some(ItemKind::Potion(PotionEffect::Heal(_))) => {
            look.prop("potion_drop", "health", Vector2::ZERO);
        }
        Some(ItemKind::Potion(PotionEffect::Fury { .. })) => {
            look.prop("potion_drop", "swift", Vector2::ZERO);
        }
        Some(ItemKind::Material) => look.item = LoopSprite::new("loot_drop", "material"),
        _ => look.item = LoopSprite::new("loot_drop", rarity_row(item.rarity)),
    }
}
