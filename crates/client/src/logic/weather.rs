//! The weather underground (docs/WEATHER_AND_PHOTOS.md): what kinds there are, and which one a zone has
//! when. Looks and sound only: nothing here is sent, saved or felt in play.

/// A weather, and `Clear`, which is none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum Kind {
    #[default]
    Clear,
    /// Water off the roof.
    Rain,
    Spores,
    Ash,
    /// Banks of it roll through.
    Mist,
    /// Fine glass off the crystals, turning as it falls.
    Glass,
    /// A strong draught.
    Draught,
}

impl Kind {
    pub const ALL: [Kind; 7] = [
        Kind::Clear,
        Kind::Rain,
        Kind::Spores,
        Kind::Ash,
        Kind::Mist,
        Kind::Glass,
        Kind::Draught,
    ];

    /// Its name in data, flags and the console.
    pub const fn id(self) -> &'static str {
        match self {
            Kind::Clear => "clear",
            Kind::Rain => "rain",
            Kind::Spores => "spores",
            Kind::Ash => "ash",
            Kind::Mist => "mist",
            Kind::Glass => "glass",
            Kind::Draught => "draught",
        }
    }

    /// Its name for players.
    pub const fn label(self) -> &'static str {
        match self {
            Kind::Clear => "Still and clear",
            Kind::Rain => "Dripping rain",
            Kind::Spores => "Drifting spores",
            Kind::Ash => "Ash fall",
            Kind::Mist => "Rolling mist",
            Kind::Glass => "Glass dust",
            Kind::Draught => "Strong draught",
        }
    }

    pub fn named(id: &str) -> Option<Kind> {
        Self::ALL.into_iter().find(|k| k.id() == id)
    }
}

/// What the air does just now: a kind, and how strong it is (0 to 1).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Weather {
    pub kind: Kind,
    pub strength: f32,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_is_found_by_its_name() {
        for k in Kind::ALL {
            assert_eq!(Kind::named(k.id()), Some(k));
        }
        assert_eq!(Kind::named("snow"), None);
    }
}
