//! Test hooks for instruments (docs/INSTRUMENTS.md#tests):
//!
//! - `--music-give[=lute,drum]`: these instruments (all) and every sheet are owned from the start.
//! - `--music-bot=lute` : once out of loading (and, online, once somebody is here) takes it out and
//!   plays through real key events; `--music-notes=N` how many (30), `--music-beat=1..3` sets the
//!   beat first and plays to it, `--music-tune=<id>` plays along with a sheet without a mistake,
//!   `--music-then=drum` changes to another instrument half way, `--music-wait=SECS` before it starts, `--music-hold` ends on a note it never lets go of,
//!   `--music-give-tune` records what it plays and gives it to the first other player,
//!   `--music-quit=SECS` leaves that long after the last note.
//! - `--music-watch`: twice a second, what sounds here; `--music-mute=Name`: a player not to hear.
//! - `--netsim=60,80`: simulated latency and jitter from the start (`netsim` of the console).
//! - `--music-log`: every note played and heard with the machine's clock, for timing.
//! - `--music-sound`: play the voices whatever the audio driver (sound measurements).

use coop_protocol::PlayerId;
use godot::classes::{Input, InputEventKey};
use godot::global::Key;
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::bindings::{Bind, Device};
use crate::logic::music::beat::{self, SharedClock};
use crate::logic::music::scale::{self, Button};
use crate::logic::music::tunes::{self, Pace};
use crate::logic::music::wire::Stroke;
use crate::logic::music::{Instrument, Mode, music_unix_ms};
use crate::nodes::{arg_given, arg_value, now_secs, prefs};

/// Uneven steps (seconds): a rhythm that shows any shift.
const RHYTHM: [f64; 7] = [0.25, 0.25, 0.5, 0.17, 0.33, 0.4, 0.2];

struct Bot {
    inst: Instrument,
    notes: u32,
    tempo: u8,
    tune: Option<&'static tunes::Tune>,
    then: Option<Instrument>,
    hold: bool,
    give: bool,
    quit: Option<f64>,
    wait: f64,
    played: u32,
    next: f64,
    down: Option<(u32, f64)>,
    ready: bool,
    gave: bool,
    ended: Option<f64>,
}

pub(super) struct MusicTest {
    log: bool,
    give: Option<String>,
    bot: Option<Bot>,
    since: Option<f64>,
    /// When the last two frames ticked.
    frames: [f64; 2],
    watch: Option<f64>,
}

impl MusicTest {
    pub fn from_args() -> Self {
        let num = |k: &str| arg_value(k).and_then(|v| v.parse::<f64>().ok());
        // (Before the connection is made, so that every message goes the slow way.)
        if let Some(v) = arg_value("--netsim") {
            let mut v = v.split(',').map(|x| x.parse().unwrap_or(0));
            let (ms, jitter) = (v.next().unwrap_or(0), v.next().unwrap_or(0));
            crate::net::set_conditions(crate::logic::dev::netsim::Conditions::new(ms, jitter, 0));
        }
        Self {
            log: arg_given("--music-log"),
            give: arg_value("--music-give"),
            bot: arg_value("--music-bot").map(|k| Bot {
                inst: Instrument::from_key(&k).unwrap_or(Instrument::Lute),
                notes: num("--music-notes").unwrap_or(30.0) as u32,
                tempo: num("--music-beat").unwrap_or(0.0) as u8,
                tune: arg_value("--music-tune").and_then(|t| tunes::by_id(&t)),
                then: arg_value("--music-then").and_then(|k| Instrument::from_key(&k)),
                hold: arg_given("--music-hold"),
                give: arg_given("--music-give-tune"),
                quit: num("--music-quit"),
                wait: num("--music-wait").unwrap_or(1.0),
                played: 0,
                next: 0.0,
                down: None,
                ready: false,
                gave: false,
                ended: None,
            }),
            since: None,
            frames: [0.0; 2],
            watch: arg_given("--music-watch").then_some(0.0),
        }
    }

    pub fn played(&self, k: Stroke) {
        if self.log && k.on {
            godot_print!(
                "[music-test] play note={} unix={:.1}",
                k.note,
                music_unix_ms(k.at, now_secs())
            );
        }
    }

    /// How long the frame took that ended at `now`: a note can't sound sooner than in the first frame
    /// after its time, and a busy machine's frames are long.
    fn frame_secs(&self, now: f64) -> f64 {
        let [before, last] = self.frames;
        if before == 0.0 {
            // (Hardly begun: no frame to measure yet, and nothing is excused.)
            return 0.0;
        }
        now - if now - last > SAME_FRAME {
            last
        } else {
            before
        }
    }

    pub fn heard(&mut self, id: PlayerId, k: Stroke, now: f64, clock: &SharedClock) {
        if self.log {
            godot_print!(
                "[music-test] hear from=#{} note={} unix={:.1} off_ms={:.1} frame_ms={:.1} clock_ms={:.1}",
                id.0,
                k.note,
                music_unix_ms(now, now_secs()),
                (now - k.at) * 1000.0,
                self.frame_secs(now) * 1000.0,
                clock.at(now) - music_unix_ms(now, now_secs()),
            );
        }
    }
}

/// Ticks closer together than this (s) belong to one frame.
const SAME_FRAME: f64 = 0.004;

fn key_event(code: u32, down: bool) {
    let mut e = InputEventKey::new_gd();
    e.set_physical_keycode(Key::from_ord(code as i32));
    e.set_keycode(Key::from_ord(code as i32));
    e.set_pressed(down);
    Input::singleton().parse_input_event(&e);
}

/// The key a note button is on now.
fn key_of(button: Button) -> Option<u32> {
    let Button::Key(k) = button else { return None };
    let binds = prefs::get().controls;
    match binds.prompt(&format!("note_{}", k + 1), Device::Keyboard)? {
        Bind::Key { code } => Some(code),
        _ => None,
    }
}

impl Game {
    pub(super) fn music_test_tick(&mut self, s: &mut Session, _dt: f32) {
        let now = now_secs();
        let f = &mut s.music.test.frames;
        if now - f[1] > SAME_FRAME {
            *f = [f[1], now];
        }
        let first = s.music.test.since.is_none();
        let since = *s.music.test.since.get_or_insert(now);
        if first && let Some(list) = s.music.test.give.clone() {
            for i in Instrument::ALL {
                if list.is_empty() || list.split(',').any(|k| k == i.key()) {
                    self.character.music.give(i);
                }
            }
            for t in tunes::tunes() {
                self.character.music.give_sheet(&t.id);
            }
        }
        if first && let Some(name) = arg_value("--music-mute") {
            prefs::update_unsaved(|s| s.music.set_muted(&name, true));
        }
        if let Some(t) = &mut s.music.test.watch
            && now > *t
        {
            *t = now + 0.5;
            godot_print!("[music-test] now {}", Self::music_line(s));
        }
        let Some(mut b) = s.music.test.bot.take() else {
            return;
        };
        self.music_bot(s, &mut b, now, since);
        s.music.test.bot = Some(b);
    }

    fn music_bot(&mut self, s: &mut Session, b: &mut Bot, now: f64, since: f64) {
        if let Some((code, until)) = b.down
            && now >= until
        {
            key_event(code, false);
            b.down = None;
        }
        if now - since < b.wait || s.net.is_some() && (s.my_id.is_none() || s.remotes.is_empty()) {
            // (Whoever we wait for may take a moment to see us, too.)
            b.next = now + 1.5;
            return;
        }
        if !b.ready {
            if now < b.next {
                return;
            }
            self.character.music.give(b.inst);
            self.character.music.last = b.inst.key().to_owned();
            self.character.music.full = false;
            self.music_take_out(s, b.inst);
            if s.music.playing().is_none() {
                b.next = now + 0.5;
                return;
            }
            if b.tempo != 0 && s.music.band.beat.tempo != b.tempo {
                self.music_set_beat(s, b.tempo);
            }
            if let Some(t) = b.tune {
                self.music_start_tune(s, t);
            }
            if b.give {
                self.music_toggle_record(s);
            }
            b.ready = true;
            b.next = now + 0.5;
            return;
        }
        if b.played >= b.notes {
            if b.ended.is_none() {
                godot_print!("[music-test] played all");
            }
            let ended = *b.ended.get_or_insert(now);
            if b.give && !b.gave && b.down.is_none() {
                b.gave = true;
                self.music_toggle_record(s);
                if let Some(to) = s.remotes.keys().next().copied() {
                    self.music_give(s, self.character.music.own.len().saturating_sub(1), to);
                }
            }
            if b.quit.is_some_and(|q| now - ended > q) {
                b.quit = None;
                godot_print!("[music-test] done {}", Self::music_line(s));
                self.rpg.quit_requested = true;
                self.base().get_tree().quit();
            }
            return;
        }
        if s.music.playing().is_none() {
            return;
        }
        if b.played >= b.notes / 2
            && let Some(i) = b.then.take()
        {
            self.character.music.give(i);
            self.music_take_out(s, i);
        }
        // What to play next, if it is time for it.
        let want = if let Some(g) = &s.music.guide {
            let i = g.next;
            let due = i < g.tune.len()
                && !g.played(i)
                && match g.pace {
                    Pace::Waiting => now >= b.next,
                    Pace::Beat { .. } => g.at >= g.tune.note(i).beat - 0.01,
                };
            let note = due.then(|| g.tune.note(i).note);
            note.and_then(|n| scale::button_for(b.inst, Mode::Easy, false, n, |_, _| true))
                .map(|x| x.0)
        } else {
            (now >= b.next).then(|| Button::Key((b.played * 5 % 17) as u8))
        };
        let Some(code) = want.and_then(key_of) else {
            return;
        };
        if let Some((c, _)) = b.down.take() {
            key_event(c, false);
        }
        key_event(code, true);
        b.played += 1;
        let last = b.played == b.notes;
        b.down = (!(last && b.hold)).then_some((code, now + 0.12));
        b.next = match s.music.band.beat.bpm() {
            Some(bpm) => {
                // Eighths of the shared beat.
                let half = beat::beat_ms(bpm) / 2.0;
                let t = s.music.clock.at(now);
                s.music
                    .clock
                    .local(((t + 40.0) / half).floor() * half + half)
            }
            None => b.next.max(now - 0.02) + RHYTHM[b.played as usize % RHYTHM.len()],
        };
    }
}
