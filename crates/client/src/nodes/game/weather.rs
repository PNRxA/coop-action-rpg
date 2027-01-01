//! The weather in play: which one it is just now (`logic/weather.rs` says what the zone's clock wants),
//! what a photo, a flag or the console wants instead, and what the light rig, the sound and the log are
//! told of it (docs/WEATHER_AND_PHOTOS.md).

use godot::prelude::*;

use super::{Game, Session};
use crate::logic::enemy_ai::champion;
use crate::logic::prefs::WeatherLevel;
use crate::logic::weather::{Forecast, Kind, Weather, stays_calm};
use crate::nodes::weather::{Show, Sky, picture};
use crate::nodes::{arg_value, atmosphere, audio, prefs};

/// How much of a weather is left while a boss or a mini-boss fights.
const FIGHT_LEFT: f32 = 0.3;
/// It steps back and comes again over so many seconds.
const FIGHT_EASE: f32 = 2.0;
/// Known only after the session began (a slow server), it comes in over so many seconds.
const COME_EASE: f32 = 1.5;
/// Rain from this strength on is heard under one's feet.
const WET_FLOOR: f32 = 0.35;

/// What of the weather lasts longer than a frame.
#[derive(Default)]
pub(super) struct Watch {
    fight: f32,
    /// The zone and the kind that were logged last.
    told: Option<(String, Kind)>,
    /// What is seen now.
    now: Weather,
    /// The zone that was asked whether it always stays calm, and what it said.
    calm: Option<(String, bool)>,
    /// How far the weather has come in after a welcome that came late, 0 to 1 (`None`: before the first frame).
    come: Option<f32>,
    /// The settings' count of changes when the picture last followed them.
    settings: u32,
    /// What was logged as shown and heard: kind, how much of it, the loops, whether they have settled.
    heard: Option<(Kind, Show, u8, bool)>,
}

/// What is wanted instead of the schedule, for this run.
pub(super) struct Wanted {
    pub(super) instead: Option<Weather>,
    /// Test hook `--weather-slot=SECONDS`: so long lasts one.
    slot: Option<f64>,
}

impl Default for Wanted {
    fn default() -> Self {
        // (Test hook: as if photo mode had chosen it.)
        if let Some(w) = arg_value("--weather-picture").and_then(|v| wanted(&v)) {
            crate::nodes::weather::set_picture(Some(w));
        }
        Self {
            instead: arg_value("--weather").and_then(|v| match wanted(&v) {
                Some(w) => Some(w),
                None => {
                    godot_error!("[weather] --weather={v}: KIND or KIND:STRENGTH, of 0 to 1");
                    None
                }
            }),
            slot: arg_value("--weather-slot")
                .and_then(|v| v.parse().ok())
                .filter(|s| (3.0..=86_400.0).contains(s)),
        }
    }
}

/// How far the weather has come in, 0 to 1: all there if the zone's was known from the first frame on, else over
/// a moment once it is.
fn come_in(was: Option<f32>, known: bool, dt: f32) -> f32 {
    match was {
        None => f32::from(u8::from(known)),
        Some(k) if known => (k + dt / COME_EASE).min(1.0),
        Some(k) => k,
    }
}

/// `rain` or `rain:0.6`.
fn wanted(text: &str) -> Option<Weather> {
    let (kind, k) = text.split_once(':').unwrap_or((text, "1"));
    let strength = k.parse().ok().filter(|k| (0.0..=1.0).contains(k))?;
    let kind = Kind::named(kind)?;
    Some(Weather { kind, strength })
}

impl Game {
    /// The weather of this frame, told to the light rig (which draws it) and to the sound.
    pub(super) fn tick_weather(&mut self, s: &mut Session, dt: f32) {
        let mut w = std::mem::take(&mut s.zone.weather);
        let zone = s.zone.zone();
        let clock = self.cycle_of(s);
        // (Before the first welcome neither the world's name nor its clock is known.)
        let known = !s.online() || s.my_id.is_some();
        let come = come_in(w.come, known, dt);
        w.come = Some(come);
        // (Worked out once: this runs every frame.)
        if !w.calm.as_ref().is_some_and(|(z, _)| *z == zone.id) {
            w.calm = Some((zone.id.clone(), stays_calm(zone)));
        }
        let calm = w.calm.as_ref().is_some_and(|(_, c)| *c);
        let plan = if known {
            atmosphere::weather_table(|t| {
                let slot = self.weather.slot.unwrap_or(t.slot);
                t.at(&s.world_code, zone, calm, clock, slot)
            })
        } else {
            Forecast::default()
        };
        let trial = Self::trials_is_room(&zone.id);
        let forced = self.weather.instead.filter(|_| !trial);
        let fights = s.enemies.values().any(|e| {
            let e = e.bind();
            champion::engaged(e.brain()) || e.is_boss() && e.alive() && e.brain().fight_active()
        });
        let to = f32::from(u8::from(fights));
        w.fight += (to - w.fight).clamp(-dt / FIGHT_EASE, dt / FIGHT_EASE);
        // (Pictures of the contrast check: always as heavy as it gets.)
        if atmosphere::fronts_kept() {
            w.fight = 0.0;
        }
        let mut now = forced.unwrap_or(Weather {
            strength: plan.now.strength * come,
            ..plan.now
        });
        if known
            && !w
                .told
                .as_ref()
                .is_some_and(|(z, k)| *z == zone.id && *k == now.kind)
        {
            // (Not the world's code: whoever reads it can come in.)
            match forced {
                Some(f) => godot_print!(
                    "[weather] zone={} kind={} next=- strength={:.2} (as told)",
                    zone.id,
                    f.kind.id(),
                    f.strength
                ),
                None => godot_print!(
                    "[weather] zone={} kind={} next={} in={:.0} level={}",
                    zone.id,
                    now.kind.id(),
                    plan.next.id(),
                    plan.left,
                    prefs::weather().label()
                ),
            }
            w.told = Some((zone.id.clone(), now.kind));
        }
        now.strength *= 1.0 - (1.0 - FIGHT_LEFT) * w.fight;
        let moves = prefs::atmosphere_moves() || atmosphere::fronts_kept();
        let mut sky = Sky {
            now,
            show: match prefs::weather() {
                WeatherLevel::Off => Show::Nothing,
                _ if !moves => Show::Tint,
                WeatherLevel::Light => Show::Light,
                WeatherLevel::Full => Show::Full,
            },
            picture: false,
        };
        // A photo has the one it wants, at once and whole.
        if let Some(p) = picture() {
            sky = Sky {
                now: p,
                show: Show::Full,
                picture: true,
            };
        }
        if sky.now.kind == Kind::Clear || sky.now.strength <= 0.0 {
            sky.show = Show::Nothing;
        }
        if sky.show == Show::Nothing {
            sky.now = Weather::default();
        }
        w.now = sky.now;
        s.zone.weather = w;
        s.zone.lighting.sky = sky;
        audio::weather(sky.now);
    }

    /// Every frame, also while the session stands still behind a menu: the picture follows a changed setting at
    /// once, and what is really shown and heard is logged when it changes.
    pub(super) fn weather_frame(&mut self, s: &mut Session, paused: bool) {
        let changes = prefs::changes();
        if std::mem::replace(&mut s.zone.weather.settings, changes) != changes
            && paused
            && !self.photo_is_open()
        {
            let view = s.combat.camera.get_screen_center_position();
            self.look_from(s, view, 0.0, false);
        }
        let w = &mut s.zone.weather;
        let (loops, settled) = audio::weather_loops();
        let state = (w.now.kind, s.zone.lighting.weather_shown(), loops, settled);
        if w.heard != Some(state) {
            w.heard = Some(state);
            let heard: Vec<&str> = (Kind::ALL.iter().enumerate())
                .filter(|(i, _)| loops & (1 << i) != 0)
                .map(|(_, k)| k.id())
                .collect();
            godot_print!(
                "[weather] now kind={} show={:?} strength={:.2} loops=[{}]{}{}",
                state.0.id(),
                state.1,
                w.now.strength,
                heard.join(" "),
                if settled { "" } else { " fading" },
                if paused { " paused" } else { "" }
            );
        }
    }

    /// Whether it rains on the floor our player walks on.
    pub(super) fn rains_on_floor(s: &Session) -> bool {
        let w = s.zone.weather.now;
        w.kind == Kind::Rain && w.strength > WET_FLOOR
    }

    /// `weather` in the console: what there is, or another one for this run (`None`: the zone's).
    pub(super) fn weather_say(&self, s: &Session) -> String {
        let w = s.zone.weather.now;
        let how = match self.weather.instead {
            Some(_) => "as told",
            None => "the zone's own",
        };
        format!(
            "weather: {} {:.2} ({how}; setting {})",
            w.kind.id(),
            w.strength,
            prefs::weather().label()
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn after_a_late_welcome_it_comes_in_softly() {
        assert_eq!(come_in(None, true, 0.016), 1.0, "known at once");
        let mut k = come_in(None, false, 0.016);
        k = come_in(Some(k), false, 1.0);
        assert_eq!(k, 0.0);
        k = come_in(Some(k), true, 0.016);
        assert!(k > 0.0 && k < 0.05);
        assert_eq!(come_in(Some(k), true, 2.0), 1.0);
    }

    #[test]
    fn a_weather_is_told_by_name_and_strength() {
        let w = |kind, strength| Some(Weather { kind, strength });
        assert_eq!(wanted("rain"), w(Kind::Rain, 1.0));
        assert_eq!(wanted("mist:0.4"), w(Kind::Mist, 0.4));
        for bad in ["hail", "rain:2", "rain:", "", "ash:-1", "ash:nan"] {
            assert_eq!(wanted(bad), None, "{bad}");
        }
    }
}
