//! Playing instruments (rules: `logic/music`; design: docs/INSTRUMENTS.md): taking one out and
//! putting it away, our notes to others and theirs to us, the shared beat, following a written
//! tune, recording and playing back our own, giving one away.
//!
//! Keys and the sound of our own notes are `nodes/music_input.rs` and `nodes/music_voices.rs`;
//! this runs once a tick. The strip on screen is `nodes/music_hud.rs`, the tune book
//! `game/music_book.rs`.

use std::collections::{BTreeMap, BTreeSet};

use coop_protocol::{ClientMsg, GameEvent, MusicMsg, PlayerId};
use godot::classes::{CanvasLayer, Input, Node, Node2D};
use godot::prelude::*;

use super::{Game, Session};
use crate::logic::audio::ev;
use crate::logic::captions::{self as captions_logic, Playing};
use crate::logic::math::V2;
use crate::logic::music::beat::{self, BAR, BeatState, SharedClock, TEMPI};
use crate::logic::music::tunes::{self, Finished, Guide, Pace, Tune};
use crate::logic::music::wire::{BATCH, DELAY, Inbox, Outbox, RELEASE, Stroke};
use crate::logic::music::{Instrument, Mode, OwnTune, save, scale};
use crate::logic::quests::QuestEvent;
use crate::logic::sounds::Rank;
use crate::nodes::music_fx::NotesInAir;
use crate::nodes::music_hud::{self, MusicHud};
use crate::nodes::music_input::{Act, MusicInput};
use crate::nodes::music_voices::{self, MusicVoices, Who};
use crate::nodes::{audio, captions, display, now_secs, prefs};

/// Half a physics tick: what is due sooner than the next one starts now.
const HALF_TICK: f64 = 1.0 / 120.0;
/// Back to the resting pose after this long without a note (seconds).
const REST: f64 = 0.7;
/// The clock is asked this often until it is known well, then now and then.
const ASK_FAST: f32 = 0.25;
const ASK_SLOW: f32 = 8.0;
const ASK_FIRST: u32 = 8;
/// The game's own music stays back this long after the last note.
const DUCK_SECS: f64 = 6.0;
/// Notes that make a companion's day, and the same with another musician for Kinship.
const ENOUGH: u32 = 16;
const KINSHIP_XP: u32 = 18;

/// Another player with an instrument out.
pub(super) struct Musician {
    pub inst: Instrument,
    inbox: Inbox,
    /// What sounds of theirs here (their releases must end it).
    down: BTreeSet<u8>,
    /// The written tune they play to the beat, and the bar it began at.
    pub tune: Option<(&'static Tune, u32)>,
    /// They put it away; what is on the way is still played.
    away: bool,
    played: u32,
    last: f64,
    /// For the caption when they start.
    playing: Playing,
}

struct Recording {
    from: f64,
    strokes: Vec<Stroke>,
}

/// Something played by itself: a recording of ours, or a written tune to listen to.
struct Playback {
    start: f64,
    /// (seconds from the start, note, on).
    notes: Vec<(f64, u8, bool)>,
    next: usize,
    inst: Instrument,
    /// Others hear it too.
    shared: bool,
}

pub(in crate::nodes::game) struct MusicSession {
    input: Gd<MusicInput>,
    voices: Gd<MusicVoices>,
    layer: Gd<CanvasLayer>,
    air: NotesInAir,
    hud: Option<MusicHud>,
    pub(super) book: Option<super::music_book::Book>,
    out: Option<Instrument>,
    outbox: Outbox,
    pub(super) clock: SharedClock,
    asked: u32,
    ask_t: f32,
    pub(super) beat: BeatState,
    /// The last beat a pulse was given for.
    pulsed: i64,
    pub(super) guide: Option<Guide>,
    /// What the last time through a tune came to.
    pub(super) result: Option<(Finished, f64)>,
    record: Option<Recording>,
    playback: Option<Playback>,
    pub(super) others: BTreeMap<PlayerId, Musician>,
    /// What our character was last shown with, and at which note.
    posed: (Option<Instrument>, u32),
    /// Our notes this time, and when the last was.
    notes: u32,
    last: f64,
    down: BTreeSet<u8>,
    /// Fights begun before the instrument was taken out don't end it.
    fought_at: f32,
    hp: i32,
    zone: String,
    /// Any note heard here (the game's own music steps back).
    heard: f64,
    /// Played together with, this session (Kinship once each).
    together: BTreeSet<String>,
    /// Asked for from the emote wheel or the pause menu.
    pub ask: bool,
    /// Width and height left to the message feed beside the strip.
    pub feed_room: Option<(f32, f32)>,
    /// Our feet in the UI's own units, while the strip is out (the UI tour).
    pub(super) feet: Vector2,
    pub(super) test: super::music_test::MusicTest,
    pub(super) found: super::music_found::Found,
}

impl MusicSession {
    pub fn new(world: &mut Gd<Node2D>, host: &mut Gd<Node>, layer: &mut Gd<CanvasLayer>) -> Self {
        let mut input = MusicInput::new_alloc();
        input.set_name("MusicInput");
        host.add_child(&input);
        let mut voices = MusicVoices::new_alloc();
        voices.set_name("MusicVoices");
        host.add_child(&voices);
        Self {
            input,
            voices,
            layer: layer.clone(),
            air: NotesInAir::new(world),
            hud: None,
            book: None,
            out: None,
            outbox: Outbox::default(),
            clock: SharedClock::default(),
            asked: 0,
            ask_t: 0.0,
            beat: BeatState::default(),
            pulsed: 0,
            guide: None,
            result: None,
            record: None,
            playback: None,
            others: BTreeMap::new(),
            posed: (None, 0),
            notes: 0,
            last: f64::MIN,
            down: BTreeSet::new(),
            fought_at: 0.0,
            hp: 0,
            zone: String::new(),
            heard: f64::MIN,
            together: BTreeSet::new(),
            ask: false,
            feed_room: None,
            feet: Vector2::ZERO,
            test: super::music_test::MusicTest::from_args(),
            found: Default::default(),
        }
    }

    pub fn free(&mut self) {
        audio::duck_music(f64::MIN);
        if let Some(mut h) = self.hud.take() {
            h.free();
        }
        if let Some(mut b) = self.book.take() {
            b.free();
        }
        self.input.queue_free();
        self.voices.queue_free();
    }

    /// The canvas layer of the HUD (the tune book hangs on it).
    pub(super) fn layer(&self) -> Gd<CanvasLayer> {
        self.layer.clone()
    }

    /// What is wrong with the strip's drawn text (the UI tour).
    pub(super) fn strip_issues(&self) -> Vec<String> {
        self.hud.as_ref().map_or_else(Vec::new, MusicHud::issues)
    }

    /// The instrument in our hands.
    pub fn playing(&self) -> Option<Instrument> {
        self.out
    }

    pub fn book_open(&self) -> bool {
        self.book.is_some()
    }

    /// The player's keys are not the game's.
    pub fn captures_input(&self) -> bool {
        self.out.is_some() || self.book.is_some()
    }

    /// A menu or a pause comes over it: held notes end. `tools`: the developer tools have the keys.
    pub fn let_go(&mut self, tools: bool) {
        if tools {
            self.input.bind_mut().step_aside();
        } else if self.input.bind().active() {
            self.input.bind_mut().let_go();
        }
    }

    /// The shared beat now, with its fraction, while one is on.
    pub(super) fn beat_now(&self) -> Option<(u16, f64)> {
        let bpm = self.beat.bpm()?;
        Some((bpm, beat::beat_at(bpm, self.clock.at(now_secs()))))
    }

    pub(super) fn recording(&self) -> Option<f64> {
        self.record.as_ref().map(|r| now_secs() - r.from)
    }

    pub(super) fn playing_back(&self) -> bool {
        self.playback.is_some()
    }

    /// Musicians in the zone besides us, and the tune one of them plays that we could join.
    pub(super) fn to_join(&self) -> Option<(PlayerId, &'static Tune)> {
        self.beat.bpm()?;
        let mine = self.guide.as_ref().map(|g| g.tune.id.as_str());
        self.others
            .iter()
            .filter(|(_, m)| !m.away)
            .find_map(|(id, m)| m.tune.map(|t| (*id, t.0)))
            .filter(|(_, t)| mine != Some(t.id.as_str()))
    }
}

fn say(s: &Session, msg: MusicMsg) {
    s.send(ClientMsg::Event(GameEvent::Music { to: None, msg }));
}

impl Game {
    /// Why no instrument can be played now.
    fn music_wait(&self, s: &Session) -> Option<&'static str> {
        let p = s.player.bind();
        if !p.alive() || !s.combat.vitals.is_alive() {
            Some("Not while you are down")
        } else if s.trials.running() {
            Some("Music after the trial")
        } else if s.trade_wait().is_some() {
            Some("Music after the fight")
        } else if !p.on_floor() || p.swimming() {
            Some("Find your feet first")
        } else {
            None
        }
    }

    /// Takes `inst` out (or changes to it).
    pub(super) fn music_take_out(&mut self, s: &mut Session, inst: Instrument) {
        if let Some(why) = self.music_wait(s) {
            s.toast(why);
            return;
        }
        let first = s.music.out.is_none();
        if first {
            s.music.notes = 0;
            s.music.fought_at = s.combat.last_fight_t;
            s.music.hp = s.player.bind().hp;
            s.music.outbox.clear();
            // Nobody else plays: a beat left on by somebody gone is not worth keeping.
            if s.music.beat.tempo != 0 && s.music.others.is_empty() {
                self.music_set_beat(s, 0);
            }
            godot_print!("[music] took out {}", inst.key());
        } else {
            // (A recording is on one instrument, and so is what is still to be sent.)
            self.music_stop_record(s);
            music_voices::silence(Who::Me);
            Self::music_all_up(s);
            self.music_send_batch(s, true);
        }
        s.music.out = Some(inst);
        self.character.music.last = inst.key().to_owned();
        say(
            s,
            MusicMsg::Hold {
                instrument: inst.num(),
            },
        );
        self.music_pose(s, 0);
        if s.music.book.is_none() {
            self.music_keys(s, true);
        }
        audio::play(ev::EQUIP);
    }

    /// Gives the keys to the instrument, or back.
    pub(super) fn music_keys(&mut self, s: &mut Session, on: bool) {
        let mode = if self.character.music.full {
            Mode::Full
        } else {
            Mode::Easy
        };
        let mut i = s.music.input.bind_mut();
        match s.music.out.filter(|_| on) {
            Some(inst) => i.begin(inst, mode),
            None => i.end(None),
        }
    }

    /// Drops what plays by itself, and ends what it holds (not what the hands do).
    fn music_cut_playback(s: &mut Session) {
        if s.music.playback.take().is_none() {
            return;
        }
        let hands = s.music.input.bind().held();
        let at = now_secs();
        for note in std::mem::take(&mut s.music.down) {
            if hands.contains(&note) {
                s.music.down.insert(note);
                continue;
            }
            music_voices::end(Who::Me, note);
            s.music.outbox.play(Stroke {
                at,
                note,
                on: false,
            });
        }
    }

    /// Every note of ours ends, here and for the others.
    fn music_all_up(s: &mut Session) {
        s.music.input.bind_mut().let_go();
        s.music.playback = None;
        let at = now_secs();
        for note in std::mem::take(&mut s.music.down) {
            music_voices::end(Who::Me, note);
            s.music.outbox.play(Stroke {
                at,
                note,
                on: false,
            });
        }
        // (What the keys let go of is in `down` already.)
        let _ = s.music.input.bind_mut().drain();
    }

    pub(super) fn music_put_away(&mut self, s: &mut Session, why: Option<&str>) {
        let Some(inst) = s.music.out else { return };
        Self::music_all_up(s);
        self.music_send_batch(s, true);
        self.music_stop_record(s);
        self.music_stop_tune(s);
        if let Some(b) = &mut s.music.book {
            b.free();
        }
        s.music.book = None;
        let gamepad = prefs::prompt_device() == crate::logic::bindings::Device::Gamepad;
        s.music
            .input
            .bind_mut()
            .end(Some(MusicInput::away(gamepad)));
        s.music.out = None;
        s.music.result = None;
        if let Some(mut h) = s.music.hud.take() {
            h.free();
        }
        let look = self.character.effective_appearance();
        s.player.bind_mut().set_instrument(None, 0, &look);
        s.music.posed = (None, 0);
        say(s, MusicMsg::Hold { instrument: 0 });
        godot_print!(
            "[music] put away {} notes={}{}",
            inst.key(),
            s.music.notes,
            why.map_or(String::new(), |w| format!(" ({w})"))
        );
        if let Some(w) = why {
            s.toast(w);
        } else {
            audio::play(ev::EQUIP);
        }
        self.save_character_soon();
    }

    fn music_pose(&mut self, s: &mut Session, step: u32) {
        if s.music.posed == (s.music.out, step) {
            return;
        }
        s.music.posed = (s.music.out, step);
        let look = self.character.effective_appearance();
        let out = s.music.out;
        s.player.bind_mut().set_instrument(out, step, &look);
    }

    // -- the beat ---------------------------------------------------------------------------------

    /// Sets the zone's beat (0 = off) for everyone.
    pub(super) fn music_set_beat(&mut self, s: &mut Session, tempo: u8) {
        let now = s.music.clock.at(now_secs());
        s.music.beat = s.music.beat.next(tempo, now, s.my_id.map_or(0, |i| i.0));
        Self::music_say_beat(s);
        self.music_beat_changed(s);
    }

    fn music_say_beat(s: &Session) {
        let b = s.music.beat;
        if b.set != 0 {
            say(
                s,
                MusicMsg::Beat {
                    tempo: b.tempo,
                    set: b.set,
                    by: PlayerId(b.by),
                },
            );
        }
    }

    /// Walking, lively, slow, off.
    pub(super) fn music_next_beat(&mut self, s: &mut Session) {
        let next = match s.music.beat.tempo {
            0 => 2,
            2 => 3,
            3 => 1,
            _ => 0,
        };
        self.music_set_beat(s, next);
    }

    fn music_beat_changed(&mut self, s: &mut Session) {
        let b = s.music.beat;
        godot_print!("[music] beat tempo={} set={} by=#{}", b.tempo, b.set, b.by);
        s.music.pulsed = 0;
        let now = s.music.clock.at(now_secs());
        // Everyone in the same tune comes in at the same bar of the new beat.
        let set = beat::long(b.set, now);
        if let Some(g) = &mut s.music.guide {
            let pace = match b.bpm() {
                Some(bpm) => Pace::Beat {
                    start: beat::beat_at(bpm, beat::next_bar(bpm, set)).round() + f64::from(BAR),
                },
                None => Pace::Waiting,
            };
            *g = Guide::new(g.tune, pace);
            Self::music_say_tune(s);
        }
        if s.music.out.is_some() {
            s.toast(match b.bpm() {
                Some(bpm) => format!(
                    "{} beat ({bpm}): others hear you a bar later",
                    TEMPI[usize::from(b.tempo) - 1].1
                ),
                None => "No beat: play freely".to_owned(),
            });
        }
    }

    // -- written tunes --------------------------------------------------------------------------------

    fn music_say_tune(s: &Session) {
        let (tune, bar) = match &s.music.guide {
            Some(Guide {
                tune,
                pace: Pace::Beat { start },
                ..
            }) => (
                tunes::num(&tune.id),
                (*start / f64::from(BAR)).round() as u32,
            ),
            _ => (0, 0),
        };
        say(s, MusicMsg::Tune { tune, bar });
    }

    /// The keys get the scale chosen.
    fn music_scale(&mut self, s: &mut Session) {
        let mut i = s.music.input.bind_mut();
        i.let_go();
        i.mode = if self.character.music.full {
            Mode::Full
        } else {
            Mode::Easy
        };
    }

    /// Opens a sheet: to the zone's beat if one is on (with whoever plays it already), else it
    /// waits for each note.
    pub(super) fn music_start_tune(&mut self, s: &mut Session, tune: &'static Tune) {
        Self::music_cut_playback(s);
        s.music.result = None;
        // (With one hand the full scale lacks notes that the easy one has.)
        if self.character.music.full
            && let Some(inst) = s.music.out
            && !music_hud::playable(inst, Mode::Full, tune)
            && music_hud::playable(inst, Mode::Easy, tune)
        {
            self.character.music.full = false;
            self.music_scale(s);
            s.toast("Easy scale: your keys have all of this tune there");
        }
        let pace = match s.music.beat.bpm() {
            Some(bpm) => {
                let joined = s
                    .music
                    .others
                    .values()
                    .filter(|m| !m.away)
                    .find_map(|m| m.tune.filter(|t| t.0.id == tune.id).map(|t| t.1));
                let now = s.music.clock.at(now_secs());
                Pace::Beat {
                    // A bar to get ready, at least.
                    start: joined.map_or_else(
                        || beat::beat_at(bpm, beat::next_bar(bpm, now)).round() + f64::from(BAR),
                        |bar| f64::from(bar) * f64::from(BAR),
                    ),
                }
            }
            None => Pace::Waiting,
        };
        godot_print!("[music] tune {} {pace:?}", tune.id);
        s.music.guide = Some(Guide::new(tune, pace));
        Self::music_say_tune(s);
    }

    pub(super) fn music_stop_tune(&mut self, s: &mut Session) {
        if s.music.guide.take().is_some() {
            Self::music_say_tune(s);
        }
    }

    fn music_finished(&mut self, s: &mut Session, f: Finished) {
        let Some(g) = &s.music.guide else { return };
        let tune = g.tune;
        // (Nobody was playing along.)
        if f.hits == 0 {
            return;
        }
        godot_print!("[music] finished {} hits={} of={}", tune.id, f.hits, f.of);
        s.music.result = Some((f, now_secs()));
        if f.learned() {
            s.quests.push(QuestEvent::Music {
                what: crate::logic::quests::data::MusicDeed::Tune,
                tune: tune.id.clone(),
                near: Vec::new(),
                count: 1,
            });
            if self.character.music.learned.insert(tune.id.clone()) {
                s.toast(format!("You have {} by heart", tune.name));
                audio::play(ev::COSMETIC_UNLOCK);
                self.save_character_soon();
            }
        }
    }

    // -- own tunes ---------------------------------------------------------------------------------------

    pub(super) fn music_toggle_record(&mut self, s: &mut Session) {
        if s.music.record.is_some() {
            self.music_stop_record(s);
        } else if self.character.music.own.len() >= save::KEEP {
            s.toast(format!(
                "The tune book holds {} tunes of yours: drop one first",
                save::KEEP
            ));
        } else {
            s.music.record = Some(Recording {
                from: now_secs(),
                strokes: Vec::new(),
            });
            godot_print!("[music] recording");
        }
    }

    fn music_stop_record(&mut self, s: &mut Session) {
        let (Some(r), Some(inst)) = (s.music.record.take(), s.music.out) else {
            return;
        };
        let by = self.character.name.clone();
        let text = match self.character.music.keep(&by, inst, &r.strokes) {
            Some(t) => {
                godot_print!(
                    "[music] recorded '{}' notes={} secs={:.1}",
                    t.name,
                    t.presses(),
                    t.secs()
                );
                format!("Kept in your tune book: {}", t.name)
            }
            None => "Nothing was played".to_owned(),
        };
        s.toast(text);
        self.save_character_soon();
    }

    /// Plays a tune of our own for everyone (from the next bar when a beat is on).
    pub(super) fn music_play_own(&mut self, s: &mut Session, t: &OwnTune) {
        let Some(inst) = t
            .inst()
            .filter(|i| self.character.music.has(*i))
            .or(s.music.out)
        else {
            return;
        };
        if s.music.out != Some(inst) {
            self.music_take_out(s, inst);
        }
        if s.music.out != Some(inst) {
            return;
        }
        Self::music_cut_playback(s);
        self.music_stop_tune(s);
        let now = now_secs();
        let start = match s.music.beat.bpm() {
            Some(bpm) => s
                .music
                .clock
                .local(beat::next_bar(bpm, s.music.clock.at(now + 0.1))),
            None => now + 0.3,
        };
        s.music.playback = Some(Playback {
            start,
            notes: t
                .notes
                .iter()
                .map(|n| (f64::from(n.0) / 100.0, n.1 & !RELEASE, n.1 & RELEASE == 0))
                .collect(),
            next: 0,
            inst,
            shared: true,
        });
        godot_print!("[music] playing back '{}'", t.name);
    }

    /// How a written tune goes, for us alone.
    pub(super) fn music_listen(&mut self, s: &mut Session, tune: &'static Tune) {
        let Some(inst) = s.music.out else { return };
        Self::music_all_up(s);
        let b = beat::beat_ms(tune.bpm) / 1000.0;
        let mut notes = Vec::new();
        for i in 0..tune.len() {
            let n = tune.note(i);
            let note = if inst == Instrument::Drum {
                scale::ROW + 1
            } else {
                n.note
            };
            notes.push((n.beat * b, note, true));
            notes.push(((n.beat + n.len * 0.92) * b, note, false));
        }
        notes.sort_by(|a, b| a.0.total_cmp(&b.0));
        s.music.playback = Some(Playback {
            start: now_secs() + 0.3,
            notes,
            next: 0,
            inst,
            shared: false,
        });
    }

    pub(super) fn music_stop_playback(&mut self, s: &mut Session) {
        if s.music.playback.is_some() {
            Self::music_all_up(s);
        }
    }

    /// Gives own tune `i` to `to`.
    pub(super) fn music_give(&mut self, s: &mut Session, i: usize, to: PlayerId) {
        let Some(t) = self.character.music.own.get(i) else {
            return;
        };
        s.send(ClientMsg::Event(GameEvent::Music {
            to: Some(to),
            msg: MusicMsg::Give(t.to_wire()),
        }));
        let text = format!("{} sent to {}", t.name, s.remote_name(to));
        godot_print!("[music] gave '{}' to #{}", t.name, to.0);
        s.toast(text);
    }

    // -- network ------------------------------------------------------------------------------------------

    pub(super) fn music_on_clock(&mut self, s: &mut Session, sent: f64, server_ms: u64) {
        let now = now_secs();
        let busy = now - s.music.heard < 2.0;
        s.music.clock.answer(sent, now, server_ms, busy);
        s.music.asked += 1;
    }

    /// Someone came into the zone: they learn what we hold and what beat is on.
    pub(super) fn music_on_player_joined(&mut self, s: &mut Session) {
        // (Not only from those who play: the beat may have been set by one who left.)
        if let Some(i) = s.music.out {
            say(
                s,
                MusicMsg::Hold {
                    instrument: i.num(),
                },
            );
            if s.music.guide.is_some() {
                Self::music_say_tune(s);
            }
        }
        Self::music_say_beat(s);
    }

    pub(super) fn music_on_player_left(&mut self, s: &mut Session, id: PlayerId) {
        if s.music.others.remove(&id).is_some() {
            music_voices::silence(Who::Other(id));
            godot_print!("[music] #{} is gone, silenced", id.0);
        }
    }

    pub(super) fn music_on_disconnected(&mut self, s: &mut Session) {
        for id in std::mem::take(&mut s.music.others).into_keys() {
            music_voices::silence(Who::Other(id));
        }
        s.music.beat = BeatState::default();
        s.music.outbox.clear();
        // (No beat any more: a sheet that ran with it waits for its notes again.)
        if let Some(g) = &mut s.music.guide {
            *g = Guide::new(g.tune, Pace::Waiting);
        }
    }

    pub(super) fn music_on_event(&mut self, s: &mut Session, from: PlayerId, msg: MusicMsg) {
        if Some(from) == s.my_id {
            return;
        }
        let name = s.remote_name(from);
        match msg {
            MusicMsg::Hold { instrument } => match Instrument::from_num(instrument) {
                Some(inst) => {
                    if !s.remotes.contains_key(&from) {
                        return;
                    }
                    match s.music.others.get_mut(&from) {
                        Some(m) => {
                            m.inst = inst;
                            m.away = false;
                        }
                        None => {
                            godot_print!("[music] {name} took out {}", inst.key());
                            s.music.others.insert(
                                from,
                                Musician {
                                    inst,
                                    inbox: Inbox::default(),
                                    down: BTreeSet::new(),
                                    tune: None,
                                    away: false,
                                    played: 0,
                                    last: f64::MIN,
                                    playing: Playing::default(),
                                },
                            );
                        }
                    }
                }
                None => {
                    if let Some(m) = s.music.others.get_mut(&from) {
                        m.away = true;
                        m.tune = None;
                        godot_print!("[music] {name} put it away");
                    }
                }
            },
            MusicMsg::Notes { at, beat, notes } => {
                let now = now_secs();
                if !prefs::music(|m| m.hears(&name)) {
                    return;
                }
                if let Some(m) = s.music.others.get_mut(&from) {
                    let inst = m.inst.num();
                    m.inbox.hear(now, &s.music.clock, at, beat, inst, &notes);
                }
            }
            MusicMsg::Beat { tempo, set, by } => {
                let now_ms = s.music.clock.at(now_secs());
                if s.music.beat.hear(
                    BeatState {
                        tempo,
                        set,
                        by: by.0,
                    },
                    now_ms,
                ) {
                    self.music_beat_changed(s);
                }
            }
            MusicMsg::Tune { tune, bar } => {
                if let Some(m) = s.music.others.get_mut(&from) {
                    m.tune = tunes::by_num(tune).map(|t| (t, bar));
                    if let Some((t, _)) = m.tune {
                        godot_print!("[music] {name} plays {} from bar {bar}", t.id);
                    }
                }
            }
            MusicMsg::Give(t) => {
                // Only from somebody here, and not from one we don't want to hear.
                if !s.remotes.contains_key(&from) || prefs::music(|m| m.is_muted(&name)) {
                    return;
                }
                let Some(t) = OwnTune::from_wire(t) else {
                    return;
                };
                let title = t.name.clone();
                if self.character.music.receive(t) {
                    godot_print!("[music] {name} gave '{title}'");
                    s.toast(format!(
                        "{name} gives you a tune: {title} (in your tune book)"
                    ));
                    audio::play(ev::ITEM);
                    self.save_character_soon();
                } else {
                    s.toast(format!(
                        "{name} has a tune for you, but {} wait in your tune book: keep or drop one",
                        save::WAITING
                    ));
                }
            }
        }
    }

    fn music_send_batch(&mut self, s: &mut Session, all: bool) {
        if s.remotes.is_empty() || s.net.is_none() {
            s.music.outbox.clear();
            return;
        }
        let now = now_secs();
        // (`all`: nothing waits for its batch to fill.)
        let by = if all { now + BATCH } else { now };
        while let Some(mut notes) = s.music.outbox.batch(by) {
            if all {
                let early = (BATCH * 1000.0) as u8;
                notes
                    .iter_mut()
                    .for_each(|n| n.ago = n.ago.saturating_sub(early));
            }
            say(
                s,
                MusicMsg::Notes {
                    at: beat::short(s.music.clock.at(now)),
                    beat: s.music.beat.tempo,
                    notes,
                },
            );
        }
    }

    // -- every tick -----------------------------------------------------------------------------------------

    /// One of our notes began or ended (the voice of a pressed key already did).
    fn music_stroke(&mut self, s: &mut Session, inst: Instrument, k: Stroke, by_hand: bool) {
        if k.on {
            s.music.down.insert(k.note);
            s.music.notes += 1;
            s.music.last = k.at;
            s.music.heard = k.at;
            let (feet, facing) = {
                let p = s.player.bind();
                (p.feet(), p.facing())
            };
            s.music.air.rise(inst, k.note, feet, facing);
            let step = s.music.notes;
            self.music_pose(s, step);
            if by_hand {
                self.music_heard_by(s, step);
                if let Some(g) = &mut s.music.guide
                    && let (_, Some(f)) = g.press(inst, k.note)
                {
                    self.music_finished(s, f);
                }
            }
        } else if !s.music.down.remove(&k.note) {
            return;
        }
        if by_hand && let Some(r) = &mut s.music.record {
            r.strokes.push(k);
        }
    }

    /// Good company: a companion likes it (as much as being petted, and no more often), another
    /// musician is Kinship once a session, and quests may ask for it.
    fn music_heard_by(&mut self, s: &mut Session, notes: u32) {
        if notes.is_multiple_of(4) {
            s.quests.push(QuestEvent::Music {
                what: crate::logic::quests::data::MusicDeed::Notes,
                tune: String::new(),
                near: Vec::new(),
                count: 4,
            });
        }
        if !notes.is_multiple_of(ENOUGH) {
            return;
        }
        if s.player.bind().companion().is_some() {
            self.companion_deed(s, crate::logic::companion::Deed::Pet);
        }
        let now = now_secs();
        let with: Vec<String> = s
            .music
            .others
            .iter()
            .filter(|(_, m)| now - m.last < 6.0 && m.played >= ENOUGH)
            .map(|(id, _)| s.remote_name(*id))
            .collect();
        for name in with {
            s.quests.push(QuestEvent::Music {
                what: crate::logic::quests::data::MusicDeed::Together,
                tune: String::new(),
                near: Vec::new(),
                count: 1,
            });
            if s.music.together.insert(name.clone()) {
                godot_print!("[music] played together with {name}");
                s.toast(format!("You and {name} play together"));
                self.skills_grant(s, "kinship", KINSHIP_XP);
            }
        }
    }

    pub(super) fn music_tick(&mut self, s: &mut Session, dt: f32) {
        self.music_clock_tick(s, dt);
        if s.music.zone != s.zone.zone_id {
            // Another zone, another beat; its people say what they hold once they see us.
            s.music.zone = s.zone.zone_id.clone();
            self.music_put_away(s, None);
            self.music_on_disconnected(s);
        }
        self.music_hands(s);
        self.music_playback(s);
        self.music_send_batch(s, false);
        self.music_others(s);
        self.music_beat_tick(s);
        self.music_book_tick(s, dt);
        self.music_found_tick(s, dt);
        s.music.air.tick(dt);
        audio::duck_music(s.music.heard + DUCK_SECS);
        s.social.music_hold = s.music.captures_input();
        self.music_hud_tick(s, dt);
        self.music_test_tick(s, dt);
    }

    fn music_clock_tick(&mut self, s: &mut Session, dt: f32) {
        if s.net.is_none() || s.my_id.is_none() {
            if !s.music.clock.ready() || s.net.is_none() && s.music.asked > 0 {
                let unix = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map_or(0, |d| d.as_millis() as u64);
                s.music.clock = SharedClock::solo(unix, now_secs());
                s.music.asked = 0;
            }
            return;
        }
        s.music.ask_t -= dt;
        if s.music.ask_t <= 0.0 {
            // (What we made of it alone doesn't count.)
            if s.music.asked == 0 {
                s.music.clock = SharedClock::default();
            }
            s.music.ask_t = if s.music.asked < ASK_FIRST {
                ASK_FAST
            } else {
                ASK_SLOW
            };
            s.send(ClientMsg::Clock { sent: now_secs() });
        }
    }

    /// Taking out and putting away, and what the hands did since the last tick.
    fn music_hands(&mut self, s: &mut Session) {
        if s.music.out.is_none() {
            let free = !self.menu_is_open()
                && !self.pause_is_open()
                && !s.social.blocks_hotkeys()
                && !s.social.captures_input()
                && !s.quests.captures_input()
                && !s.coop.captures_input()
                && !s.lodging.captures_input()
                && !s.zone.overlay_open()
                && !self.prof_busy(s);
            let pressed = free && Input::singleton().is_action_just_pressed("instrument");
            if std::mem::take(&mut s.music.ask) || pressed {
                match self.character.music.at_hand() {
                    Some(i) => self.music_take_out(s, i),
                    None => {
                        s.toast("No instrument yet: Odile keeps some that nobody came back for")
                    }
                }
            }
            return;
        }
        let fight = s.combat.last_fight_t > s.music.fought_at || s.enc.boss_active;
        let hp = s.player.bind().hp;
        let hurt = hp < s.music.hp;
        s.music.hp = hp;
        let gone = {
            let p = s.player.bind();
            !p.alive()
                || p.swimming()
                || !s.combat.vitals.is_alive()
                || p.velocity().length() > 200.0
        };
        if fight || hurt || gone || s.trials.running() || s.quests.dialogue_open() {
            let why = (fight || hurt).then_some("You put the music away: a fight");
            self.music_put_away(s, why);
            return;
        }
        // A menu, the chat line or the developer tools over it: the keys are theirs meanwhile.
        let covered = self.menu_is_open()
            || self.pause_is_open()
            || s.social.chat_is_open()
            // (A trade asked for, its window, the Party window.)
            || s.coop.captures_input()
            || s.music.book.is_some();
        let tools = self.dev_ui_open();
        let active = s.music.input.bind().active();
        if tools {
            s.music.input.bind_mut().step_aside();
        } else if covered && active {
            self.music_keys(s, false);
        } else if !covered && (!active || !prefs::input_blanked()) {
            self.music_keys(s, true);
        }
        let Some(inst) = s.music.out else { return };
        let (strokes, acts) = s.music.input.bind_mut().drain();
        for k in strokes {
            // (Playing over a playback ends it; both at once would sound like neither.)
            if k.on {
                Self::music_cut_playback(s);
            }
            s.music.outbox.play(k);
            s.music.test.played(k);
            self.music_stroke(s, inst, k, true);
        }
        for a in acts {
            match a {
                Act::PutAway => {
                    if s.music.guide.is_some() || s.music.playback.is_some() {
                        // First out of the tune, then away.
                        self.music_stop_playback(s);
                        self.music_stop_tune(s);
                    } else {
                        self.music_put_away(s, None);
                        return;
                    }
                }
                Act::Scale => {
                    self.character.music.full = !self.character.music.full;
                    self.music_scale(s);
                    audio::play(ev::UI_MOVE);
                }
                Act::Beat => self.music_next_beat(s),
                Act::Book => {
                    self.music_stop_record(s);
                    self.music_open_book(s);
                    return;
                }
                Act::Record => self.music_toggle_record(s),
                Act::Chat => {
                    self.music_keys(s, false);
                    Self::open_chat(s);
                    return;
                }
            }
        }
        if let Some(r) = &s.music.record
            && now_secs() - r.from > save::LONGEST + 5.0
        {
            self.music_stop_record(s);
        }
        if now_secs() - s.music.last > REST && s.music.down.is_empty() {
            self.music_pose(s, 0);
        }
    }

    /// What plays by itself.
    fn music_playback(&mut self, s: &mut Session) {
        let Some(mut p) = s.music.playback.take() else {
            return;
        };
        let now = now_secs();
        while let Some(&(at, note, on)) = p.notes.get(p.next) {
            let due = p.start + at;
            if due > now + HALF_TICK {
                break;
            }
            p.next += 1;
            let k = Stroke { at: due, note, on };
            if on {
                music_voices::start(Who::Me, p.inst, note, None);
            } else {
                music_voices::end(Who::Me, note);
            }
            if p.shared {
                s.music.outbox.play(k);
            }
            self.music_stroke(s, p.inst, k, false);
        }
        if p.next < p.notes.len() {
            s.music.playback = Some(p);
        }
    }

    /// Others' notes whose time has come, their poses, and who has finished.
    fn music_others(&mut self, s: &mut Session) {
        let now = now_secs();
        let ids: Vec<PlayerId> = s.music.others.keys().copied().collect();
        for id in ids {
            let Some(mut r) = s.remotes.get(&id).cloned() else {
                self.music_on_player_left(s, id);
                continue;
            };
            let (feet, facing) = {
                let b = r.bind();
                (b.feet(), b.facing())
            };
            let hears = prefs::music(|m| m.hears(&r.bind().player_name));
            let who = Who::Other(id);
            let Some(m) = s.music.others.get_mut(&id) else {
                continue;
            };
            if !hears && (!m.inbox.is_empty() || !m.down.is_empty()) {
                m.inbox.clear();
                m.down.clear();
                music_voices::silence(who);
            }
            for (k, inst) in m.inbox.take(now + HALF_TICK) {
                let inst = Instrument::from_num(inst).unwrap_or(m.inst);
                if k.on {
                    music_voices::start(who, inst, k.note, Some(feet));
                    m.down.insert(k.note);
                    m.played += 1;
                    m.last = now;
                    s.music.air.rise(inst, k.note, feet, facing);
                    let far = (feet - s.player.bind().feet()).length();
                    if far < music_voices::CARRY {
                        s.music.heard = now;
                        if m.playing.note(inst, now) {
                            let at = V2::new(feet.x, feet.y);
                            captions::tell(&captions_logic::music(inst), Some(at), Rank::Small);
                        }
                    }
                    s.music.test.heard(id, k, now, &s.music.clock);
                } else {
                    m.down.remove(&k.note);
                    music_voices::end(who, k.note);
                }
            }
            music_voices::place(who, feet);
            let step = if now - m.last < REST || !m.down.is_empty() {
                m.played
            } else {
                0
            };
            // (Put away and off already: what is on the way is only heard.)
            let off = m.away && r.bind().anim() != coop_protocol::AnimState::Idle;
            if m.away && m.inbox.is_empty() {
                s.music.others.remove(&id);
                music_voices::silence(who);
                r.bind_mut().set_instrument(None, 0);
            } else if off {
                r.bind_mut().set_instrument(None, 0);
            } else {
                r.bind_mut().set_instrument(Some(m.inst), step);
            }
        }
    }

    fn music_beat_tick(&mut self, s: &mut Session) {
        let Some(bpm) = s.music.beat.bpm() else {
            return;
        };
        let ahead = music_voices::output_delay().1.clamp(0.0, 0.1) + HALF_TICK;
        let at = beat::beat_at(bpm, s.music.clock.at(now_secs() + ahead));
        let n = at.floor() as i64;
        if s.music.out.is_some()
            && n != s.music.pulsed
            && s.music.pulsed != 0
            && prefs::music(|m| m.pulse)
        {
            music_voices::pulse(n.rem_euclid(i64::from(BAR)) == 0);
        }
        s.music.pulsed = n;
        let now = beat::beat_at(bpm, s.music.clock.at(now_secs()));
        let over = s.music.guide.as_mut().and_then(|g| g.tick(now));
        if let Some(f) = over {
            self.music_finished(s, f);
        }
    }

    fn music_hud_tick(&mut self, s: &mut Session, dt: f32) {
        let Some(inst) = s.music.out.filter(|_| s.music.book.is_none()) else {
            if let Some(mut h) = s.music.hud.take() {
                h.free();
            }
            s.music.feed_room = None;
            if s.music.out.is_none() {
                s.combat.camera.bind_mut().look_aside(0.0);
            }
            return;
        };
        let now = now_secs();
        let mut hud = s
            .music
            .hud
            .take()
            .unwrap_or_else(|| MusicHud::new(&mut s.music.layer));
        // (As `display::tip_and`: the world view's place in the UI's own units.)
        let feet = {
            let f = s.player.bind().feet();
            let l = display::current();
            let at = display::world_viewport()
                .map_or(Transform2D::IDENTITY, |v| v.get_canvas_transform())
                * Vector2::new(f.x, f.y);
            (at + Vector2::new(l.origin.0 - l.ui_origin.0, l.origin.1 - l.ui_origin.1))
                / l.ui_layer_scale
        };
        s.music.feet = feet;
        {
            let mut cam = s.combat.camera.bind_mut();
            let shifted = cam.shifted();
            let by = music_hud::make_way(feet, shifted);
            cam.look_aside(by);
            // (Where we stand once it has.)
            let x = feet.x + shifted - by;
            s.music.feed_room = crate::logic::display::feed_room(display::ui_scale(), (x, feet.y));
        }
        let m = &s.music;
        let i = m.input.bind();
        let view = music_hud::View {
            inst,
            feet,
            mode: i.mode,
            held: i.held(),
            shift: i.shift(),
            beat: m.beat_now(),
            tempo: m.beat.tempo,
            guide: m.guide.as_ref(),
            result: m.result.filter(|r| now - r.1 < 5.0).map(|r| r.0),
            recording: m.recording(),
            playing_back: m.playback.is_some(),
            with: m
                .others
                .iter()
                .filter(|(_, o)| !o.away)
                .map(|(id, o)| (s.remote_name(*id), o.inst))
                .collect(),
            join: m
                .to_join()
                .map(|(id, t)| (s.remote_name(id), t.name.as_str())),
        };
        hud.update(&view, dt);
        drop(view);
        drop(i);
        s.music.hud = Some(hud);
    }

    // -- for tests and the console ------------------------------------------------------------------------------

    pub(super) fn music_line(s: &Session) -> String {
        let (held, started) = music_voices::stats();
        let shift = s.music.input.bind().shift();
        format!(
            "out={} notes={} held={held} started={started} beat={} others={} delay_ms={:.0} rtt_ms={:.1} octave={} sharp={} full={}",
            s.music.out.map_or("-", Instrument::key),
            s.music.notes,
            s.music.beat.tempo,
            s.music.others.len(),
            DELAY * 1000.0,
            s.music.clock.rtt().unwrap_or(0.0),
            shift.octave,
            shift.sharp,
            s.music.input.bind().mode == Mode::Full,
        )
    }
}
