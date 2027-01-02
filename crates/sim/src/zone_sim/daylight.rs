//! The zone's wakelamps (rules: [`crate::daylight`]). Whether one still burns is memory, and the zone's own:
//! players, foes and whoever comes later must agree on it. It says every change as the lamp's prop state
//! ([`GameEvent::PropChanged`]), and how it stands now with the other props of [`super::Kept`], which newcomers
//! and a zone that is taken up again get.

use std::collections::BTreeMap;

use super::ZoneSim;
use crate::daylight::{Daylight, Lamp, LampState, is_lamp};
use coop_protocol::GameEvent;

/// Blows on a cap closer together than this are one (s): a blade is in it for several ticks.
const BLOW_GAP: f32 = 0.1;

/// The zone's lights and what was said of its lamps.
#[derive(Default)]
pub struct Lights {
    pub(super) day: Daylight,
    /// How each lamp was told to stand, and the seconds until a blow counts on it again.
    told: Vec<(Told, f32)>,
}

/// What of a lamp's state is news. (Not every tenth of a second.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Told {
    #[default]
    Cold,
    Held,
    Burns,
    Capped(u8),
}

fn told(l: &Lamp) -> Told {
    match l.state() {
        LampState::Cold => Told::Cold,
        LampState::Burning { held: true, .. } => Told::Held,
        LampState::Burning { .. } => Told::Burns,
        LampState::Capped { blows } => Told::Capped(blows),
    }
}

impl Lights {
    pub(super) fn new(day: Daylight) -> Self {
        let told = vec![Default::default(); day.lamps().len()];
        Self { day, told }
    }
}

impl ZoneSim {
    /// The lights, the lamps and the dust as they are now, for foes and tests.
    pub fn daylight(&self) -> &Daylight {
        &self.lights.day
    }

    /// The zone goes on from how its props stood. `going`: somebody was in it until now. (A lamp nobody has
    /// been at is cold.)
    pub(super) fn lamps_from(&mut self, props: &BTreeMap<String, u8>, going: bool) {
        for (id, word) in props.iter().filter(|_| going) {
            if let Some(i) = self.lights.day.lamp(id) {
                let l = &mut self.lights.day.lamps_mut()[i];
                l.hears(*word);
                // (They have it already. That nobody holds it any more they don't.)
                self.lights.told[i].0 = told(l);
                l.goes_on();
            }
        }
    }

    /// How the lamps stand, as props.
    pub(super) fn lamp_props(&self) -> impl Iterator<Item = (String, u8)> {
        let lamps = self.lights.day.lamps().iter();
        lamps.map(|l| (l.id.clone(), l.word()))
    }

    pub(super) fn lamp_ids(&self) -> impl Iterator<Item = &str> {
        self.lights.day.lamps().iter().map(|l| l.id.as_str())
    }

    pub(super) fn lamps_tick(&mut self, dt: f32) {
        if self.lights.day.is_empty() {
            return;
        }
        // (Whoever is down keeps a lamp awake too.)
        let people = &self.people;
        let here = |l: &Lamp| {
            let mut all = people.values().filter(|p| p.st.is_some());
            all.any(|p| l.wakes(p.feet))
        };
        self.lights.day.tick(dt, self.clock.cycle, here);
        for i in 0..self.lights.told.len() {
            let l = &self.lights.day.lamps()[i];
            let now = told(l);
            let t = &mut self.lights.told[i];
            t.1 = (t.1 - dt).max(0.0);
            if std::mem::replace(&mut t.0, now) == now {
                continue;
            }
            let (id, state) = (l.id.clone(), l.word());
            self.log(format!("[light] {id} {now:?}"));
            self.say(GameEvent::PropChanged { id, state });
        }
    }

    /// A foe puts a cap on lamp `i` (an index of [`Daylight::lamps`]): for `secs`, or until players have struck it
    /// `blows` times. Its light is gone at once; its dust crumbles for a moment more.
    pub fn lamp_cap(&mut self, i: usize, secs: f32, blows: u8) {
        if let Some(l) = self.lights.day.lamps_mut().get_mut(i) {
            l.put_cap(secs, blows);
        }
    }

    /// The cap of lamp `i` is taken off (whoever put it there is gone, or has to leave one free).
    pub fn lamp_uncap(&mut self, i: usize) {
        if let Some(l) = self.lights.day.lamps_mut().get_mut(i) {
            l.take_cap();
        }
    }

    /// A player struck lamp `id`. `false`: there is no such lamp.
    pub(super) fn lamp_struck(&mut self, id: &str) -> bool {
        let Some(i) = self.lights.day.lamp(id) else {
            return false;
        };
        let wait = &mut self.lights.told[i].1;
        if *wait <= 0.0 {
            *wait = BLOW_GAP;
            self.lights.day.lamps_mut()[i].strike();
        }
        true
    }
}

/// The states of a zone's props that aren't lamps': what is worth keeping when nobody is there.
pub fn without_lamps(props: &mut BTreeMap<String, u8>) {
    props.retain(|id, _| !is_lamp(id));
}
