//! The weather underground, drawn and heard (docs/WEATHER_AND_PHOTOS.md; which one is where and when:
//! `logic/weather.rs`).

use std::cell::Cell;

use crate::logic::weather::Weather;

thread_local! {
    /// The weather of a photo instead of the zone's.
    static PICTURE: Cell<Option<Weather>> = const { Cell::new(None) };
}

/// Photo mode's own weather: there at once, whatever the zone's is and however much of it the settings
/// allow. `None`: the zone's again.
pub fn set_picture(w: Option<Weather>) {
    PICTURE.set(w);
}

pub fn picture() -> Option<Weather> {
    PICTURE.get()
}
