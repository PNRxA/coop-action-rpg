//! The voices of played instruments (rules: `logic/music`).
//!
//! One node owns every player: the local player's own voices are flat and start the moment they
//! are asked for (from the input event itself, `nodes/music_input.rs`), other players' are placed
//! where they stand, fade with distance and go through their own bus. Each note plays the nearest
//! recording at the right speed. Whoever starts a note names it (who, which note); a held one
//! sounds until it is ended, or [`MAX_HOLD`] seconds.

use std::cell::RefCell;

use coop_protocol::PlayerId;
use godot::classes::{
    AudioServer, AudioStream, AudioStreamPlayer, AudioStreamPlayer2D, INode, Node,
};
use godot::prelude::*;

use super::{gv, now_secs};
use crate::logic::audio::{Bus, linear_to_db};
use crate::logic::math::V2;
use crate::logic::music::catalog::{SampleSet, samples};
use crate::logic::music::wire::MAX_HOLD;
use crate::logic::music::{Instrument, scale};

/// Voices of our own, of one other player, and of all others together.
const OWN: usize = 12;
const EACH: usize = 8;
const OTHERS: usize = 32;
/// How far an instrument carries (px); a screen is 640 wide.
pub const CARRY: f32 = 560.0;
/// Everything a little down: up to a dozen notes ring at once.
const LEVEL_DB: f32 = -9.0;
const PULSE_DB: f32 = -14.0;
/// The same note struck again: the old one makes way in this time.
const CUT: f32 = 0.05;

/// Whose note it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Who {
    Me,
    Other(PlayerId),
}

enum Out {
    Flat(Gd<AudioStreamPlayer>),
    World(Gd<AudioStreamPlayer2D>),
}

struct Voice {
    out: Out,
    who: Who,
    note: u8,
    /// Still held (its end is to come).
    held: bool,
    sustains: bool,
    started: f64,
    release: f32,
    db: f32,
    /// (seconds into the fade, its length).
    fade: Option<(f32, f32)>,
    busy: bool,
}

impl Voice {
    fn playing(&self) -> bool {
        match &self.out {
            Out::Flat(p) => p.is_playing(),
            Out::World(p) => p.is_playing(),
        }
    }
    fn stop(&mut self) {
        match &mut self.out {
            Out::Flat(p) => p.stop(),
            Out::World(p) => p.stop(),
        }
        self.busy = false;
        self.held = false;
        self.fade = None;
    }
    fn set_db(&mut self, db: f32) {
        match &mut self.out {
            Out::Flat(p) => p.set_volume_db(db),
            Out::World(p) => p.set_volume_db(db),
        }
    }
    fn end(&mut self, secs: f32) {
        self.held = false;
        if self.fade.is_none_or(|(t, d)| d - t > secs) {
            self.fade = Some((0.0, secs.max(0.01)));
        }
    }
}

thread_local! {
    static NODE: RefCell<Option<Gd<MusicVoices>>> = const { RefCell::new(None) };
}

fn with<R>(f: impl FnOnce(&mut MusicVoices) -> R) -> Option<R> {
    let mut gd = NODE.with(|d| d.borrow().clone())?;
    gd.is_instance_valid().then(|| f(&mut gd.bind_mut()))
}

/// Starts a note. `at`: where the player stands (`None` for our own).
pub fn start(who: Who, inst: Instrument, note: u8, at: Option<V2>) {
    with(|v| v.start(who, inst, note, at));
}

/// Lets go of a note (nothing happens to one that rings by itself).
pub fn end(who: Who, note: u8) {
    with(|v| {
        for x in v
            .voices
            .iter_mut()
            .filter(|x| x.busy && x.held && x.who == who && x.note == note)
        {
            if x.sustains {
                let r = x.release;
                x.end(r);
            } else {
                x.held = false;
            }
        }
    });
}

/// Ends everything `who` plays, ringing or not.
pub fn silence(who: Who) {
    with(|v| {
        for x in v.voices.iter_mut().filter(|x| x.busy && x.who == who) {
            x.end(0.15);
        }
    });
}

pub fn silence_all() {
    with(|v| {
        v.voices
            .iter_mut()
            .filter(|x| x.busy)
            .for_each(|x| x.end(0.1))
    });
}

/// `who` moved.
pub fn place(who: Who, at: V2) {
    with(|v| {
        for x in v.voices.iter_mut().filter(|x| x.busy && x.who == who) {
            if let Out::World(p) = &mut x.out {
                p.set_global_position(gv(at));
            }
        }
    });
}

/// The shared beat, for us alone.
pub fn pulse(first: bool) {
    with(|v| v.pulse(first));
}

/// Notes held right now by anybody, and notes started so far (tests).
pub fn stats() -> (usize, u32) {
    with(|v| {
        let held = v.voices.iter().filter(|x| x.busy && x.held && x.sustains);
        (held.count(), v.started)
    })
    .unwrap_or_default()
}

/// Seconds from asking for a sound now until it leaves the engine: the rest of the current mix
/// step and the driver's buffer.
pub fn output_delay() -> (f64, f64) {
    let s = AudioServer::singleton();
    (s.get_time_to_next_mix(), s.get_output_latency())
}

#[derive(GodotClass)]
#[class(base = Node, init)]
pub struct MusicVoices {
    base: Base<Node>,
    voices: Vec<Voice>,
    /// Per instrument (in the order of `Instrument::ALL`), its streams.
    streams: Vec<Vec<Option<Gd<AudioStream>>>>,
    beat: Vec<Option<Gd<AudioStream>>>,
    /// Headless: everything but the sound.
    dry: bool,
    started: u32,
}

#[godot_api]
impl INode for MusicVoices {
    fn ready(&mut self) {
        // Notes end properly while a menu pauses the game.
        self.base_mut()
            .set_process_mode(godot::classes::node::ProcessMode::ALWAYS);
        // (The dummy driver mixes too; measuring sound without a sound card asks for it.)
        self.dry = !super::arg_given("--music-sound")
            && (godot::classes::DisplayServer::singleton().get_name() == "headless"
                || AudioServer::singleton().get_driver_name() == "Dummy");
        let load = |set: &SampleSet| {
            set.samples
                .iter()
                .map(|s| {
                    godot::tools::try_load::<AudioStream>(&s.path)
                        .map_err(|e| godot_warn!("[music] {}: {e}", s.path))
                        .ok()
                })
                .collect::<Vec<_>>()
        };
        let all = samples();
        self.streams = Instrument::ALL
            .iter()
            .map(|i| all.instruments.get(i.key()).map_or_else(Vec::new, load))
            .collect();
        self.beat = all.instruments.get("metronome").map_or_else(Vec::new, load);
        NODE.with(|n| *n.borrow_mut() = Some(self.to_gd()));
    }

    fn exit_tree(&mut self) {
        NODE.with(|n| *n.borrow_mut() = None);
        self.voices.iter_mut().for_each(Voice::stop);
    }

    fn process(&mut self, dt: f64) {
        let now = now_secs();
        for v in self.voices.iter_mut().filter(|v| v.busy) {
            if v.held && now - v.started > MAX_HOLD {
                v.end(0.4);
            }
            if let Some((t, d)) = &mut v.fade {
                *t += dt as f32;
                let k = 1.0 - *t / *d;
                if k <= 0.0 {
                    v.stop();
                } else {
                    let db = v.db + linear_to_db(k);
                    v.set_db(db);
                }
            } else if !self.dry && !v.playing() || self.dry && !v.held && now - v.started > 2.0 {
                v.busy = false;
                v.held = false;
            }
        }
    }
}

impl MusicVoices {
    fn start(&mut self, who: Who, inst: Instrument, note: u8, at: Option<V2>) {
        let Some(set) = samples().instruments.get(inst.key()) else {
            return;
        };
        let drum = inst == Instrument::Drum;
        let Some((i, rate)) = set.pick(drum, note) else {
            return;
        };
        let stream = self.streams[inst.index()].get(i).cloned().flatten();
        for v in self
            .voices
            .iter_mut()
            .filter(|v| v.busy && v.who == who && v.note == note)
        {
            v.end(CUT);
        }
        let db = LEVEL_DB + set.gain_db + scale::level_db(inst, note);
        let id = self.free_voice(who);
        let v = &mut self.voices[id];
        match &mut v.out {
            Out::Flat(p) => {
                p.set_volume_db(db);
                p.set_pitch_scale(rate);
                if let (Some(s), false) = (&stream, self.dry) {
                    p.set_stream(s);
                    p.play();
                }
            }
            Out::World(p) => {
                p.set_volume_db(db);
                p.set_pitch_scale(rate);
                p.set_global_position(gv(at.unwrap_or_default()));
                if let (Some(s), false) = (&stream, self.dry) {
                    p.set_stream(s);
                    p.play();
                }
            }
        }
        v.who = who;
        v.note = note;
        v.held = true;
        v.sustains = inst.sustains();
        v.started = now_secs();
        v.release = set.release_ms / 1000.0;
        v.db = db;
        v.fade = None;
        v.busy = true;
        self.started += 1;
    }

    /// A voice for `who`: an idle one, a new one, or their oldest (or, among others, anybody's).
    fn free_voice(&mut self, who: Who) -> usize {
        let mine = who == Who::Me;
        let same = |v: &Voice| matches!(v.out, Out::Flat(_)) == mine;
        let oldest = |vs: &[Voice], f: &dyn Fn(&Voice) -> bool| {
            vs.iter()
                .enumerate()
                .filter(|(_, v)| v.busy && f(v))
                .min_by(|a, b| a.1.started.total_cmp(&b.1.started))
                .map(|(i, _)| i)
        };
        let count = self
            .voices
            .iter()
            .filter(|v| v.busy && v.who == who)
            .count();
        if count >= if mine { OWN } else { EACH }
            && let Some(i) = oldest(&self.voices, &|v| v.who == who)
        {
            self.voices[i].stop();
            return i;
        }
        if let Some(i) = self.voices.iter().position(|v| !v.busy && same(v)) {
            return i;
        }
        if !mine
            && self.voices.iter().filter(|v| same(v)).count() >= OTHERS
            && let Some(i) = oldest(&self.voices, &same)
        {
            self.voices[i].stop();
            return i;
        }
        let out = if mine {
            let mut p = AudioStreamPlayer::new_alloc();
            p.set_bus(Bus::Sfx.name());
            self.base_mut().add_child(&p);
            Out::Flat(p)
        } else {
            let mut p = AudioStreamPlayer2D::new_alloc();
            p.set_bus(Bus::Players.name());
            p.set_max_distance(CARRY);
            p.set_attenuation(1.0);
            self.base_mut().add_child(&p);
            Out::World(p)
        };
        self.voices.push(Voice {
            out,
            who,
            note: 0,
            held: false,
            sustains: false,
            started: 0.0,
            release: 0.0,
            db: 0.0,
            fade: None,
            busy: false,
        });
        self.voices.len() - 1
    }

    fn pulse(&mut self, first: bool) {
        let Some(s) = self.beat.get(usize::from(!first)).cloned().flatten() else {
            return;
        };
        // (Not through `start`: it is nobody's note.)
        let mut p = self
            .base()
            .try_get_node_as::<AudioStreamPlayer>("Pulse")
            .unwrap_or_else(|| {
                let mut p = AudioStreamPlayer::new_alloc();
                p.set_name("Pulse");
                p.set_bus(Bus::Sfx.name());
                p.set_volume_db(PULSE_DB);
                self.base_mut().add_child(&p);
                p
            });
        if !self.dry {
            p.set_stream(&s);
            p.play();
        }
    }
}
