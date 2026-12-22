//! The strip shown while an instrument is in hand.

use coop_protocol as _;
use godot::classes::{CanvasLayer, Control};
use godot::prelude::*;

use crate::logic::music::scale::Shift;
use crate::logic::music::tunes::{Finished, Guide};
use crate::logic::music::{Instrument, Mode};

/// Everything the strip shows.
pub struct View<'a> {
    pub inst: Instrument,
    pub mode: Mode,
    /// Notes whose keys are down.
    pub held: Vec<u8>,
    /// Sharp / octave held.
    pub shift: Shift,
    /// The shared beat: bpm and the beat now with its fraction (beat % 4 = place in the bar).
    pub beat: Option<(u16, f64)>,
    pub tempo: u8,
    pub guide: Option<&'a Guide>,
    /// The last time through a tune, for some seconds.
    pub result: Option<Finished>,
    /// Seconds recorded so far.
    pub recording: Option<f64>,
    pub playing_back: bool,
    /// Others playing in the zone.
    pub with: Vec<(String, Instrument)>,
    /// Somebody plays a written tune to the beat that we could join.
    pub join: Option<(String, &'a str)>,
}

pub struct MusicHud {
    root: Gd<Control>,
}

impl MusicHud {
    pub fn new(layer: &mut Gd<CanvasLayer>) -> Self {
        let mut root = Control::new_alloc();
        root.set_name("MusicStrip");
        layer.add_child(&root);
        Self { root }
    }

    pub fn update(&mut self, _v: &View, _dt: f32) {}

    pub fn free(&mut self) {
        self.root.queue_free();
    }
}
