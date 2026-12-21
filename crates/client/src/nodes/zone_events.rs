//! `ZoneEvents`: signals other systems can connect to without touching the zone code.
//!
//! One instance lives at `World/ZoneEvents` for the whole play session. From Rust (inside
//! `Game`): `s.zone.events.signals().chest_opened().connect_other(&obj, |o, id, pos| ...)`;
//! from GDScript: `$World/ZoneEvents.chest_opened.connect(func(id, pos): ...)`.
//!
//! Chest loot is already wired (`Game::chest_loot`); the signal is for extra listeners
//! (VFX, audio, achievements...).

use godot::prelude::*;

#[derive(GodotClass)]
#[class(base = Node, init)]
pub struct ZoneEvents {
    base: Base<Node>,
}

#[godot_api]
impl ZoneEvents {
    /// A treasure chest was opened by the local player. `chest_id` is stable (`<zone>/chestN`).
    #[signal]
    pub fn chest_opened(chest_id: GString, position: Vector2);

    /// The local player talked to the merchant (shop UI hook).
    #[signal]
    pub fn merchant_interact(position: Vector2);

    /// The local player arrived in a zone.
    #[signal]
    pub fn zone_entered(zone_id: GString);

    /// The local player touched a checkpoint shrine (new respawn point).
    #[signal]
    pub fn checkpoint_activated(zone_id: GString, position: Vector2);
}
