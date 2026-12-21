//! Settings screen (volume per bus), persisted by the audio director in `user://settings.json`.

use godot::classes::HSlider;
use godot::prelude::*;

use super::Game;
use crate::logic::audio::{Bus, ev};
use crate::nodes::{audio, ui};

impl Game {
    pub(super) fn show_settings(&mut self) {
        let gd = self.to_gd();
        let (root, mut col) = ui::centered_panel();
        col.add_child(&ui::label("Settings", ui::FONT_TITLE));
        col.add_child(&ui::label("Volume", ui::FONT));
        let volumes = audio::volumes();
        for bus in Bus::ALL {
            let mut slider = HSlider::new_alloc();
            slider.set_min(0.0);
            slider.set_max(1.0);
            slider.set_step(0.05);
            slider.set_value(f64::from(volumes.get(bus)));
            slider.set_custom_minimum_size(Vector2::new(160.0, 12.0));
            slider.signals().value_changed().connect(move |v: f64| {
                audio::set_volume(bus, v as f32);
                // Audible preview on the bus being changed.
                match bus {
                    Bus::Sfx => audio::play(ev::HIT),
                    Bus::Ui | Bus::Master => audio::play(ev::UI_MOVE),
                    _ => {}
                }
            });
            col.add_child(&ui::row(bus.name(), &slider));
        }
        let back = ui::button("Back");
        back.signals().pressed().connect_other(&gd, |g: &mut Self| {
            audio::play(ev::UI_CANCEL);
            g.show_menu();
        });
        col.add_child(&back);
        col.add_child(&ui::label(
            "In game: E (hold) revive a downed teammate, G ping",
            ui::FONT_SMALL,
        ));
        self.set_ui(root);
    }
}
