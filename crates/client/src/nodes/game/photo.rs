//! Photo mode (docs/WEATHER_AND_PHOTOS.md, rules in `logic/photo`): a free camera and a few choices for
//! a picture. Alone the game stands still meanwhile; in a shared world it goes on, the character stands,
//! and whatever happens to them closes it at once.
//!
//! Nearly everything it changes is only drawn: the world view leaves out parts of the world by their
//! bits (`nodes/display.rs`, [`part`]), the pose is held by the rig, the weather is the picture's own.
//! [`Game::photo_close`] takes all of it back, whatever ends it. The page is in `photo_page.rs`.
//!
//! Test hooks: `--photo-dir=DIR`; `[photo] before` and `[photo] after` say how things stood.

use std::collections::HashSet;
use std::rc::Rc;

use coop_protocol::AnimState;
use godot::classes::{CanvasLayer, Input, Node2D, Sprite2D};
use godot::prelude::*;

use super::photo_page::{Click, Page};
use super::{Game, Session};
use crate::logic::audio::ev;
use crate::logic::bindings::{Bind, Device};
use crate::logic::math::V2;
use crate::logic::photo::file::{Place, Saved, Writer};
use crate::logic::photo::keys::{Keys, MOVES, Repeat};
use crate::logic::photo::{
    Camera, Choice, GRADES, Pose, Row, SPEED, Situation, There, Watch, Why, ends, refusal, veil,
};
use crate::logic::social::{EMOTES, emote_pose};
use crate::logic::stats::WeaponClass;
use crate::logic::zone::TILE;
use crate::nodes::appearance_rig::Posed;
use crate::nodes::display::{self, part};
use crate::nodes::enemy::EnemyNode;
use crate::nodes::photo::{self as picture, Picture, home, show_folder};
use crate::nodes::{audio, fx, gv, hands, lighting, lv, prefs, speech, theme, weather, zone_view};

/// The game has its input back after so long, whatever is still held.
const LET_GO_SECS: f32 = 1.0;
/// How long quitting waits for a photo on its way to the disk.
const QUIT_WAIT: std::time::Duration = std::time::Duration::from_secs(10);

/// The white of the shutter: how long, and how strong at most.
const BLINK_SECS: f32 = 0.16;
const BLINK: f32 = 0.5;

/// What stays from one photo mode to the next.
#[derive(Default)]
pub(super) struct PhotoState {
    open: Option<Box<Open>>,
    writing: Option<Writer>,
    last: Option<Saved>,
    /// It is closed, but these keys of it are still down: the game would hear them as pressed anew.
    letting_go: Option<(Vec<Bind>, f32)>,
    /// A line on the title screen, and how long it stays.
    title: Option<(Gd<CanvasLayer>, f32)>,
}

impl PhotoState {
    pub(super) fn is_open(&self) -> bool {
        self.open.is_some()
    }
}

/// It is open.
struct Open {
    picture: Picture,
    page: Page,
    camera: Camera,
    choice: Choice,
    /// What of it is on the screen.
    shown: Option<Choice>,
    there: There,
    row: Row,
    page_up: bool,
    online: bool,
    then: Watch,
    keys: [Keys; 2],
    epoch: u32,
    /// Inputs that were down in the last tick.
    was: HashSet<Bind>,
    repeat: [Repeat; 4],
    /// Put back when it closes: the layers put away, where the camera was, the pose.
    layers: Vec<Gd<CanvasLayer>>,
    view: Vector2,
    pose: (Option<AnimState>, f32),
    /// Rooms nobody could know of: the closed gates they were worked out for, the rock over them, and the
    /// foes in there.
    shut: Vec<veil::Cell>,
    rock: Option<Gd<Node2D>>,
    foes: Vec<Gd<EnemyNode>>,
    bubble: Option<Gd<Node2D>>,
    blink: f32,
    /// How the last photo went.
    note: String,
    /// The input is given back later ([`PhotoState::letting_go`]).
    keep_input: bool,
}

impl Drop for Open {
    fn drop(&mut self) {
        // Whatever ended it, a panic in the middle of it too: the world is on the screen again, whole and in
        // its own weather, with the layers over it and nothing of ours, and the game has its input.
        display::set_mask(0);
        weather::set_picture(None);
        for e in self.foes.iter_mut().filter(|e| e.is_instance_valid()) {
            e.set_visibility_layer(1);
        }
        for n in [self.rock.take(), self.bubble.take()].into_iter().flatten() {
            if n.is_instance_valid() {
                n.free();
            }
        }
        for l in self.layers.iter_mut().filter(|l| l.is_instance_valid()) {
            l.set_visible(true);
        }
        self.picture.free();
        self.page.free();
        if !self.keep_input {
            prefs::blank_for_photo(false);
        }
    }
}

fn device(i: usize) -> Device {
    [Device::Keyboard, Device::Gamepad][i]
}

/// How far an input is pushed, 0 to 1.
fn amount(b: Bind) -> f32 {
    let Bind::Axis { axis, positive } = b else {
        return if hands::is_down(b) { 1.0 } else { 0.0 };
    };
    let dead = prefs::get().input.deadzone;
    let i = Input::singleton();
    let a = godot::global::JoyAxis::from_ord(i32::from(axis));
    let sign = if positive { 1.0 } else { -1.0 };
    (0..4)
        .map(|d| (i.get_joy_axis(d, a) * sign - dead) / (1.0 - dead))
        .fold(0.0, f32::max)
        .min(1.0)
}

fn axis(m: &[Vec<Bind>; 4]) -> V2 {
    let one = |l: &[Bind]| l.iter().map(|b| amount(*b)).fold(0.0, f32::max);
    V2::new(one(&m[1]) - one(&m[0]), one(&m[3]) - one(&m[2]))
}

/// The layers of the HUD, the windows and the menus.
fn hud_layers(g: &Game, s: &Session) -> impl Iterator<Item = Gd<CanvasLayer>> {
    let of = |n: Gd<Node>| {
        let all: Vec<_> = n.get_children().iter_shared().collect();
        all.into_iter()
            .filter_map(|c| c.try_cast::<CanvasLayer>().ok())
    };
    of(g.base().clone().upcast())
        .chain(of(s.world_root.clone().upcast()))
        .filter(|l| (0..100).contains(&l.get_layer()) && l.get_name() != Page::LAYER_NAME)
}

impl Open {
    fn mask(&self) -> u32 {
        let c = &self.choice;
        let off = |on: bool, bit: u32| if on { 0 } else { bit };
        part::NEVER
            | off(c.names, part::NAMES)
            | off(c.others, part::OTHERS)
            | off(c.pet, part::PET)
    }

    fn down(&self, l: &[Bind]) -> bool {
        l.iter().any(|b| hands::is_down(*b))
    }

    fn pressed(&self, l: &[Bind]) -> bool {
        l.iter()
            .any(|b| hands::is_down(*b) && !self.was.contains(b))
    }

    /// Notes what is down now, so that a press counts once.
    fn note_keys(&mut self) {
        let all = self.keys.iter().flat_map(Keys::all).map(|(b, _)| b);
        self.was = all.filter(|b| hands::is_down(*b)).collect();
    }
}

impl Game {
    pub(super) fn photo_is_open(&self) -> bool {
        self.photo.is_open()
    }

    fn photo_situation(&self, s: &Session) -> Situation {
        Situation {
            down: !s.combat.vitals.is_alive() || !s.player.bind().alive() || s.player.bind().downed,
            duel: s.coop.duel.on(),
            travelling: s.zone.fade_active() || s.coop.travelling() || s.zone.awaiting_welcome,
            talking: s.quests.dialogue_open() || s.quests.captures_input(),
            trading: s.coop.trade.captures_input(),
            busy: self.photo_window(s) || s.social.captures_input() || self.prof_busy(s),
            lantern: s.trials.carrying(s.my_id),
            trial: s.net.is_some() && s.trials.running(),
            boss_fight: s.net.is_some() && s.enc.boss_active,
            since_combat: s.time - s.combat.last_fight_t,
            dev_camera: self.dev_view_is_on(),
        }
    }

    /// Something else is on the screen, or waits for an answer.
    fn photo_window(&self, s: &Session) -> bool {
        self.menu_is_open()
            || s.zone.overlay_open()
            || s.coop.captures_input()
            || s.coop.wev.results_open()
            || s.lodging.captures_input()
            || s.social.inspect_open()
            || Self::photo_asked(s)
    }

    fn photo_asked(s: &Session) -> bool {
        s.coop.duel.asking.invited().is_some()
            || s.coop.trade.phase() == Some(crate::logic::trade::Phase::Invited)
    }

    fn photo_watch(&self, s: &Session) -> Watch {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let mut h = DefaultHasher::new();
        s.zone.zone_id.hash(&mut h);
        let p = s.player.bind();
        Watch {
            zone: h.finish(),
            alive: s.combat.vitals.is_alive() && p.alive() && !p.downed,
            hp: p.hp,
            blows: s.combat.blows,
            online: s.net.is_some(),
            boss: s.net.is_some() && s.enc.boss_active,
            trial: s.net.is_some() && s.trials.running(),
            friends_down: s.remotes.values().filter(|r| r.bind().is_downed()).count() as u32,
            asked: Self::photo_asked(s),
            travelling: s.zone.fade_active() || s.coop.travelling(),
            window: self.photo_window(s) || s.quests.dialogue_open(),
        }
    }

    /// How things stand, for the log: what has to be the same again afterwards, and what the world does.
    fn photo_line(&self, s: &Session) -> String {
        let cam = s.combat.camera.get_global_position().round();
        let p = s.player.bind();
        let mut hidden = hud_layers(self, s)
            .filter(|l| !l.is_visible())
            .map(|l| l.get_name().to_string())
            .collect::<Vec<_>>();
        hidden.sort();
        let foes: Vec<String> = s
            .enemies
            .iter()
            .map(|(id, e)| {
                let f = e.bind().feet();
                let seen = e.get_visibility_layer();
                format!("{}@{:.1},{:.1}/{seen}", id.0, f.x, f.y)
            })
            .collect();
        format!(
            "cam={:.0},{:.0} zoom={} mask={} hidden=[{}] pose={:?} held={} facing={} weather={:?} hold={} veil={} | t={:.2} at={:.0},{:.0} foes={}",
            cam.x,
            cam.y,
            s.combat.camera.get_zoom().x,
            display::mask(),
            hidden.join(","),
            p.pose,
            p.photo_held(),
            p.facing(),
            weather::picture(),
            s.social.photo_hold,
            s.zone.lighting.veil.is_some(),
            s.time,
            p.feet().x,
            p.feet().y,
            foes.join(" ")
        )
    }

    /// For the input scripts' `state`.
    pub(super) fn photo_input_state(&self) -> String {
        let Some(o) = &self.photo.open else {
            return "none".into();
        };
        let at = o.camera.centre();
        let under = self.session.as_ref().is_some_and(|s| {
            let social = s.social.chat_is_open() || s.social.wheel_is_open();
            social || s.music.captures_input() || self.photo_window(s)
        });
        format!(
            "at={:.0},{:.0} zoom={} page={} row={:?}{}",
            at.x,
            at.y,
            o.camera.zoom,
            o.page_up,
            o.row,
            if under { " SOMETHING UNDER IT" } else { "" }
        )
    }

    /// Its key, asked first: with something else on the screen it says why not.
    pub(super) fn photo_key(&mut self) -> bool {
        if !hands::just_pressed("photo") {
            return false;
        }
        let Some(s) = &self.session else { return false };
        // (The key is a letter there, or a note.)
        let typing = s.social.chat_is_open() || s.social.music_hold || s.social.wheel_is_open();
        let field = (self.base().get_viewport())
            .and_then(|v| v.gui_get_focus_owner())
            .is_some_and(|c| c.try_cast::<godot::classes::LineEdit>().is_ok());
        if typing || field || self.menu_is_open() || self.photo_is_open() {
            return false;
        }
        self.photo_open();
        true
    }

    pub(super) fn photo_open(&mut self) {
        if self.photo_is_open() {
            return;
        }
        let Some(mut s) = self.session.take() else {
            return;
        };
        match refusal(&self.photo_situation(&s)) {
            Some(why) => {
                godot_print!("[photo] not now: {why}");
                s.toast(why);
                audio::play(ev::UI_LOCKED);
            }
            None => self.photo_begin(&mut s),
        }
        self.session = Some(s);
    }

    fn photo_begin(&mut self, s: &mut Session) {
        godot_print!("[photo] before {}", self.photo_line(s));
        let online = s.net.is_some();
        let view = s.combat.camera.get_global_position();
        let camera = Camera::new(lv(view), s.level.pixel_size());
        let c = prefs::get().controls;
        let keys = [0, 1].map(|i| Keys::of(&c, device(i)));
        let mut parent = self.base().clone().upcast::<Node>();
        // (A lodging's name has its owner's in it.)
        let place = match crate::logic::lodging::owner_of(&s.zone.zone_id) {
            Some(_) => "A lodging at Lanternrest".to_owned(),
            None => super::travel::zone_label(s, &s.zone.zone_id),
        };
        let mut picture = Picture::new(&mut parent, &place);
        picture.set_camera(&camera);
        let pose = {
            let p = s.player.bind();
            (p.pose, p.pose_t)
        };
        let game = self.to_gd();
        let mut o = Box::new(Open {
            picture,
            page: Page::new(&mut parent, &game, online),
            camera,
            choice: Choice::new(&prefs::get().photo),
            shown: None,
            there: There::default(),
            row: Row::Shoot,
            page_up: true,
            online,
            then: self.photo_watch(s),
            keys,
            epoch: prefs::epoch(),
            was: HashSet::new(),
            repeat: Default::default(),
            layers: Vec::new(),
            view,
            pose,
            shut: Vec::new(),
            rock: None,
            foes: Vec::new(),
            bubble: None,
            blink: 0.0,
            note: String::new(),
            keep_input: false,
        });
        // What opened it does nothing in it.
        o.note_keys();
        o.repeat.iter_mut().for_each(Repeat::block);
        s.social.photo_hold = true;
        // (Nothing begun with a key goes on under it.)
        s.interact_up.drop_press();
        Self::coop_ping_drop(s);
        self.photo.letting_go = None;
        prefs::blank_for_photo(true);
        self.photo.open = Some(o);
        self.photo_veil(s, true);
        self.photo_show(s, 0.0);
        audio::play(ev::INVENTORY_OPEN);
        speech::say_as(
            "title",
            "Photo mode",
            crate::logic::speech::Priority::Normal,
        );
        if online {
            let text = "The world keeps running!";
            speech::say_as("title", text, crate::logic::speech::Priority::Normal);
        }
        self.photo_say_row();
        godot_print!("[photo] open (solo={})", !online);
    }

    /// The end of it, whatever it was (`why`): everything is as it was before, the input is free.
    pub(super) fn photo_close(&mut self, s: &mut Session, why: Why) {
        let Some(mut o) = self.photo.open.take() else {
            return;
        };
        s.social.photo_hold = false;
        let zone = s.zone.zone().clone();
        (s.zone.lighting).set_veil(&zone, s.zone.secrets.cells(), None);
        // (Nothing of these can have come up; if it did, it goes with it.)
        s.social.close_wheel_now();
        s.social.close_chat_now();
        Self::coop_ping_drop(s);
        self.photo_let_go(&mut o);
        self.dev_hud_back(std::mem::take(&mut o.layers));
        {
            let mut p = s.player.bind_mut();
            p.set_photo(None);
            // (Walking on, or being hit, ended the pose already.)
            if o.online && p.pose.is_some() {
                p.set_pose(o.pose.0, Some(o.pose.1));
            }
        }
        {
            let mut c = s.combat.camera.bind_mut();
            c.set_free(None);
            c.reset_view();
        }
        s.combat.camera.set_global_position(o.view);
        let kept = o.choice.kept();
        // (Its own Drop: the rest of it.)
        drop(o);
        if prefs::get().photo != kept {
            prefs::update(|p| p.photo = kept);
        }
        self.keys_used_frame = godot::classes::Engine::singleton().get_physics_frames();
        audio::play(ev::INVENTORY_CLOSE);
        godot_print!("[photo] closed: {why:?}");
        godot_print!("[photo] after {}", self.photo_line(s));
        if let Some(text) = why.text() {
            s.toast(text);
        }
    }

    /// Every tick, after the session's own. `still`: the game stands still.
    pub(super) fn photo_mode_tick(&mut self, s: &mut Session, dt: f32, still: bool) {
        if !self.photo_is_open() {
            return;
        }
        let now = self.photo_watch(s);
        if let Some(o) = &mut self.photo.open {
            if let Some(why) = ends(&o.then, &now) {
                return self.photo_close(s, why);
            }
            o.then.hp = o.then.hp.max(now.hp);
            o.then.friends_down = o.then.friends_down.min(now.friends_down);
        }
        if !self.photo_input(s, dt) {
            return self.photo_close(s, Why::Left);
        }
        self.photo_veil(s, false);
        self.photo_show(s, dt);
        if still {
            // The air, the lights and the weather go on.
            if let Some(o) = &self.photo.open {
                let at = gv(o.camera.world());
                self.look_from(s, at, dt, true);
            }
        }
    }

    /// The game gets its input back: at once, or when the keys that did something here are up (they are
    /// pressed anew to it otherwise: the one that leaves would open the pause menu).
    fn photo_let_go(&mut self, o: &mut Open) {
        // (Up is "use this", too: it counts as such a key.)
        let moves: Vec<Bind> = (o.keys.iter())
            .flat_map(|k| k.camera[..2].iter().flatten().copied())
            .collect();
        let all = o.keys.iter().flat_map(Keys::all).map(|(b, _)| b);
        let held: Vec<Bind> = all
            .filter(|b| hands::is_down(*b) && !moves.contains(b))
            .collect();
        o.keep_input = true;
        self.photo.letting_go = Some((held, LET_GO_SECS));
        self.photo_letting_go(0.0);
    }

    fn photo_letting_go(&mut self, dt: f32) {
        let Some((held, left)) = &mut self.photo.letting_go else {
            return;
        };
        *left -= dt;
        if *left > 0.0 && held.iter().any(|b| hands::is_down(*b)) {
            return;
        }
        self.photo.letting_go = None;
        prefs::blank_for_photo(false);
        if self.menu_is_open() || self.pause_is_open() || prefs::tools_have_input() {
            return;
        }
        // Who holds Left or Right already, goes.
        let c = prefs::get().controls;
        let ways = MOVES[..2]
            .iter()
            .filter_map(|a| c.get(a))
            .flat_map(|b| b.all());
        for b in ways.filter(|b| matches!(b, Bind::Key { .. }) && hands::is_down(*b)) {
            if let Ok(mut k) = prefs::gd_event(b).try_cast::<godot::classes::InputEventKey>() {
                k.set_pressed(true);
                Input::singleton().parse_input_event(&k);
            }
        }
    }

    /// Every frame, with a session or without.
    pub(super) fn photo_frame(&mut self, dt: f32) {
        self.photo_letting_go(dt);
        self.photo_written();
        if let Some((l, left)) = &mut self.photo.title {
            *left -= dt;
            if *left <= 0.0 || self.session.is_some() {
                l.queue_free();
                self.photo.title = None;
            }
        }
    }

    /// The game ends: a photo on its way is waited for, but not for ever.
    pub(super) fn photo_quit(&mut self) {
        let Some(w) = self.photo.writing.take() else {
            return;
        };
        match w.wait(QUIT_WAIT) {
            Some(Ok(f)) => godot_print!("[photo] saved {} in {}", f.name(), f.place.id()),
            Some(Err(e)) => godot_print!("[photo] not saved: {e}"),
            None => godot_print!("[photo] not saved: the folder doesn't answer"),
        }
    }

    /// Word of a photo when there is no game any more to say it in.
    fn photo_say_on_title(&mut self, text: &str) {
        let mut layer = CanvasLayer::new_alloc();
        layer.set_name("PhotoWord");
        layer.set_layer(60);
        let mut l = super::frontend::outlined(text, theme::bad(), theme::FONT);
        l.set_position(Vector2::new(0.0, 4.0));
        l.set_size(Vector2::new(640.0, 14.0));
        l.set_horizontal_alignment(godot::global::HorizontalAlignment::CENTER);
        l.set_mouse_filter(godot::classes::control::MouseFilter::IGNORE);
        layer.add_child(&l);
        self.base_mut().add_child(&layer);
        let secs = crate::nodes::notices::secs(8.0);
        if let Some((mut old, _)) = self.photo.title.replace((layer, secs)) {
            old.queue_free();
        }
    }

    /// A photo on its way to the disk has arrived, or not.
    fn photo_written(&mut self) {
        let Some(done) = self.photo.writing.as_ref().and_then(Writer::poll) else {
            return;
        };
        self.photo.writing = None;
        self.photo_word(done);
    }

    /// Says how it went, wherever the player is by now.
    fn photo_word(&mut self, done: Result<Saved, String>) {
        let failed = done.is_err();
        // (The voice and the log hear the kind of folder; its name may be the player's own.)
        let (text, told) = match done {
            Ok(f) => {
                godot_print!("[photo] saved {} in {}", f.name(), f.place.id());
                let both = f.notes(home().as_deref());
                self.photo.last = Some(f);
                both
            }
            Err(e) => {
                godot_print!("[photo] not saved: {e}");
                audio::play(ev::UI_LOCKED);
                let text = format!("The photo couldn't be saved ({e})");
                (text.clone(), text)
            }
        };
        match (&mut self.photo.open, &mut self.session) {
            (Some(o), _) => {
                speech::note(&told);
                o.note = text;
            }
            (None, None) => {
                speech::note(&told);
                if failed {
                    self.photo_say_on_title(&text);
                }
            }
            (None, Some(s)) => {
                godot_print!("[game] {told}");
                s.rpg.hud.private_message(&text, &told);
            }
        }
    }

    // -- input --------------------------------------------------------------------------------

    /// Returns false to leave.
    fn photo_input(&mut self, s: &mut Session, dt: f32) -> bool {
        let Some(mut o) = self.photo.open.take() else {
            return true;
        };
        let clicks = o.page.take_clicks();
        // (The developer tools have the keys.)
        let stay = prefs::tools_have_input() || self.photo_input_on(s, &mut o, clicks, dt);
        if o.epoch != prefs::epoch() {
            o.epoch = prefs::epoch();
            let c = prefs::get().controls;
            o.keys = [0, 1].map(|i| Keys::of(&c, device(i)));
        }
        o.note_keys();
        self.photo.open = Some(o);
        stay
    }

    fn photo_input_on(
        &mut self,
        s: &mut Session,
        o: &mut Open,
        clicks: Vec<Click>,
        dt: f32,
    ) -> bool {
        super::broken::test_panic(super::broken::Part::Photo, s.time);
        let keys = o.keys.clone();
        let mut picks: Vec<(Row, i32)> = Vec::new();
        // What a row does by itself, without a direction.
        let own = |o: &Open, r: Row| match r {
            Row::Zoom => o.camera.round(),
            _ => 1,
        };
        for c in clicks {
            match c {
                Click::Row(r) => {
                    self.photo_choose(o, r);
                    if r.is_button() {
                        picks.push((r, 1));
                    }
                }
                Click::Step(r, by) => {
                    self.photo_choose(o, r);
                    picks.push((r, by));
                }
                Click::Value(r) => {
                    self.photo_choose(o, r);
                    picks.push((r, own(o, r)));
                }
                Click::Drag(by) => o.camera.pan(by * -1.0),
                Click::Wheel(by) => picks.push((Row::Zoom, by)),
                Click::Page => picks.push((Row::Hide, 1)),
                Click::Picture => {
                    if !o.page_up {
                        picks.push((Row::Hide, 1));
                    }
                }
            }
        }
        // --- The camera ---
        let push = keys
            .iter()
            .map(|k| axis(&k.moves(o.page_up)))
            .fold(V2::ZERO, |a, b| if b.length() > a.length() { b } else { a });
        if push != V2::ZERO {
            let l = push.length().max(1.0);
            o.camera.pan(push * (SPEED * dt / l));
        }
        for k in &keys {
            if o.pressed(&k.leave) {
                return false;
            }
            for (l, r, by) in [
                (&k.zoom_in[..], Row::Zoom, 1),
                (&k.zoom_out, Row::Zoom, -1),
                (k.page.as_slice(), Row::Hide, 1),
                (k.shoot.as_slice(), Row::Shoot, 1),
                (k.home.as_slice(), Row::Home, 1),
            ] {
                if o.pressed(l) {
                    picks.push((r, by));
                }
            }
        }
        // --- The page ---
        let step: [bool; 4] = std::array::from_fn(|i| {
            let down = o.page_up && keys.iter().any(|k| o.down(&k.rows[i]));
            o.repeat[i].step(down, dt)
        });
        let accept = keys.iter().any(|k| o.pressed(&k.accept));
        if o.page_up {
            let rows = o.choice.rows(&o.there);
            let at = rows.iter().position(|r| *r == o.row).unwrap_or(0) as i32;
            let by = i32::from(step[3]) - i32::from(step[2]);
            if by != 0 {
                let to = rows[(at + by).rem_euclid(rows.len() as i32) as usize];
                self.photo_choose(o, to);
                audio::play(ev::UI_MOVE);
            }
            let turn = i32::from(step[1]) - i32::from(step[0]);
            if turn != 0 && !o.row.is_button() {
                picks.push((o.row, turn));
            }
            if accept {
                picks.push((o.row, own(o, o.row)));
            }
        } else if accept {
            picks.push((Row::Shoot, 1));
        }
        picks
            .into_iter()
            .all(|(r, by)| self.photo_pick(s, o, r, by))
    }

    /// The row `r` is the chosen one.
    fn photo_choose(&self, o: &mut Open, r: Row) {
        if o.row != r {
            o.row = r;
            Self::photo_say(o);
        }
    }

    fn photo_say(o: &Open) {
        let v = o.choice.value(o.row, o.camera.zoom, &o.there);
        let name = o.row.label();
        speech::choice(&if v.is_empty() {
            name.to_owned()
        } else {
            format!("{name}: {v}")
        });
    }

    fn photo_say_row(&self) {
        if let Some(o) = &self.photo.open {
            Self::photo_say(o);
        }
    }

    /// Does what `r` does, or gives it its next value. Returns false to leave.
    fn photo_pick(&mut self, s: &mut Session, o: &mut Open, r: Row, by: i32) -> bool {
        match r {
            Row::Leave => return false,
            Row::Shoot => self.photo_shoot(o),
            Row::Home => {
                let me = s.player.bind().feet() - V2::new(0.0, 16.0);
                o.camera.back_to(me);
                audio::play(ev::UI_CONFIRM);
            }
            Row::Hide => {
                o.page_up = !o.page_up;
                o.repeat.iter_mut().for_each(Repeat::block);
                audio::play(if o.page_up {
                    ev::UI_CONFIRM
                } else {
                    ev::UI_CANCEL
                });
                speech::choice(if o.page_up {
                    "The page"
                } else {
                    "The page is hidden"
                });
                godot_print!("[photo] page {}", if o.page_up { "up" } else { "away" });
            }
            Row::Folder => {
                if let Some(f) = &self.photo.last {
                    show_folder(f);
                }
            }
            Row::Zoom => {
                if o.camera.zoom_by(by) {
                    audio::play(ev::UI_MOVE);
                    godot_print!("[photo] zoom {}x", o.camera.zoom);
                    speech::choice(&format!("{}x", o.camera.zoom));
                }
            }
            _ => {
                o.choice.step(r, by, &o.there);
                let v = o.choice.value(r, o.camera.zoom, &o.there);
                godot_print!("[photo] {}: {v}", r.label());
                audio::play(ev::UI_MOVE);
                speech::choice(&v);
            }
        }
        true
    }

    fn photo_shoot(&mut self, o: &mut Open) {
        if self.photo.writing.is_some() {
            o.note = "The last photo is still being saved".into();
            audio::play(ev::UI_LOCKED);
            return;
        }
        audio::play(ev::CAMERA_SHUTTER);
        o.blink = BLINK * prefs::flash_scale().min(1.0);
        if o.blink > 0.0 {
            o.blink *= fx::flash_share();
        }
        let size = o.choice.size;
        godot_print!(
            "[photo] taken: {} look={} frame={} zoom={}",
            size.label(),
            GRADES[o.choice.grade].id,
            o.choice.frame.id(),
            o.camera.zoom
        );
        match o.picture.pixels() {
            Some(rgb) => {
                o.note = "Saving...".into();
                match picture::write(rgb, size.times()) {
                    Ok(w) => self.photo.writing = Some(w),
                    Err(e) => {
                        godot_print!("[photo] not saved: {e}");
                        audio::play(ev::UI_LOCKED);
                        o.note = format!("The photo couldn't be saved ({e})");
                        speech::note(&o.note);
                    }
                }
            }
            None => {
                o.note = "There is no picture without a window".into();
                godot_print!("[photo] nothing is drawn (headless)");
            }
        }
    }

    // -- the picture --------------------------------------------------------------------------

    /// The rooms that are none of the player's business. (Again when a gate opens.)
    fn photo_veil(&mut self, s: &mut Session, first: bool) {
        let Some(o) = &mut self.photo.open else {
            return;
        };
        let gates = s.zone.props.as_ref().map(|p| p.closed_gate_cells());
        let shut = gates.unwrap_or_default();
        if first || shut != o.shut {
            let zone = s.zone.zone().clone();
            let feet = s.player.bind().feet();
            let cells: HashSet<_> = veil::veiled(&zone, feet, &shut, o.camera.usual());
            o.shut = shut;
            if let Some(n) = o.rock.take() {
                n.free();
            }
            let w = o.camera.window();
            let cell = |v: f32| (v / TILE).floor() as i32;
            let window = [
                cell(w.pos.x) - 1,
                cell(w.pos.y) - 1,
                cell(w.pos.x + w.size.x) + 2,
                cell(w.pos.y + w.size.y) + 2,
            ];
            let before = s.zone.lighting.air_place();
            let laid = (s.zone.root.as_mut())
                .and_then(|root| zone_view::lay_veil(&zone, root, &cells, window, before));
            let mut walls = s.zone.secrets.cells();
            // (Always one group more, as `Moment::walls` has.)
            walls.push(laid.as_ref().map_or(Vec::new(), |v| v.front.clone()));
            o.rock = laid.map(|v| v.root);
            godot_print!(
                "[photo] {} cells nobody knows of, drawn as rock: {}",
                cells.len(),
                o.rock.is_some()
            );
            let cells = (!cells.is_empty()).then(|| Rc::new(cells));
            (s.zone.lighting).set_veil(&zone, walls, cells);
        }
        let Some(v) = &s.zone.lighting.veil else {
            return;
        };
        // Who stands in there: larger than the pocket, some of them.
        for e in o.foes.iter_mut().filter(|e| e.is_instance_valid()) {
            e.set_visibility_layer(1);
        }
        o.foes.clear();
        for e in s.enemies.values_mut() {
            let at = e.bind().center();
            if veil::hides(v, at) {
                e.set_visibility_layer(0);
                o.foes.push(e.clone());
            }
        }
    }

    /// Brings everything chosen onto the screen.
    fn photo_show(&mut self, s: &mut Session, dt: f32) {
        let layers: Vec<_> = hud_layers(self, s).filter(|l| l.is_visible()).collect();
        let wields = self.weapon_class();
        let saved = self.photo.last.is_some();
        let Some(o) = &mut self.photo.open else {
            return;
        };
        for mut l in layers {
            l.set_visible(false);
            if !o.layers.contains(&l) {
                o.layers.push(l);
            }
        }
        s.combat
            .camera
            .bind_mut()
            .set_free(Some((o.camera.world(), 1.0)));
        o.picture.set_camera(&o.camera);
        let throw = wields == Some(WeaponClass::Sling);
        o.there = {
            let p = s.player.bind();
            There {
                others: s.remotes.values().any(|r| r.bind().has_state()),
                pet: p.companion().is_some_and(|c| c.is_visible()),
                aims: wields.is_some_and(|w| {
                    crate::logic::ranged::ranged(w).is_some()
                        || crate::logic::magic::magic(w).is_some()
                }),
                moments: p.moments(o.choice.posed(), throw),
                saved,
                facing: p.facing(),
            }
        };
        display::set_mask(o.mask());
        if o.shown.as_ref() != Some(&o.choice) {
            let c = o.choice.clone();
            let was = o.shown.replace(c.clone());
            o.picture.set_grade(&GRADES[c.grade]);
            o.picture.set_frame(c.frame);
            weather::set_picture(c.picture());
            let still = c.posed() == Pose::Own && c.facing.is_none();
            let mut p = s.player.bind_mut();
            p.set_photo((!still).then_some(Posed {
                pose: c.posed(),
                moment: c.moment,
                throw,
                facing: c.facing,
            }));
            // Friends see the poses they know from the emotes.
            if o.online && was.as_ref().is_none_or(|w| w.pose != c.pose) {
                match c.posed() {
                    Pose::Anim(a) if is_emote(a) => p.set_pose(Some(a), None),
                    _ if was.is_some() => p.set_pose(o.pose.0, Some(o.pose.1)),
                    _ => {}
                }
            }
            drop(p);
            if was.is_none_or(|w| w.emote != c.emote) {
                if let Some(n) = o.bubble.take() {
                    n.free();
                }
                o.bubble = c.emote.map(|e| bubble(s, EMOTES[e].id));
            }
        }
        o.blink = (o.blink - dt * BLINK / BLINK_SECS).max(0.0);
        let mut row = o.row;
        let rows = o.choice.rows(&o.there);
        if !rows.contains(&row) {
            // (The last friend left, or the pose has one picture.)
            row = Row::Shoot;
        }
        o.row = row;
        let dev = prefs::prompt_device();
        let keys = &o.keys[usize::from(dev == Device::Gamepad)];
        let lines: Vec<_> = rows
            .into_iter()
            .map(|r| (r, o.choice.value(r, o.camera.zoom, &o.there)))
            .collect();
        o.page
            .show(&lines, row, o.page_up, &o.note, o.blink, keys, dt);
    }

    /// UI tour: the page as it is with everything on it.
    /// (`online`: as in a shared world.)
    pub(super) fn photo_tour(&mut self, away: bool, online: bool) {
        self.photo_tour_end();
        if let Some(s) = &mut self.session {
            s.combat.last_fight_t = -100.0;
        }
        self.photo_open();
        let Some(mut s) = self.session.take() else {
            return;
        };
        if let Some(o) = &mut self.photo.open {
            o.page_up = !away;
            if online {
                o.page.warn();
            }
            // (The longest of each.)
            let find = |r: Row, want: &str, c: &mut Choice, t: &There| {
                for _ in 0..40 {
                    if c.value(r, 1, t) == want {
                        break;
                    }
                    c.step(r, 1, t);
                }
            };
            let t = There {
                aims: true,
                ..o.there
            };
            find(Row::Weather, "Drifting spores", &mut o.choice, &t);
            find(Row::Pose, "Dance", &mut o.choice, &t);
            find(Row::Frame, "Lantern corners", &mut o.choice, &t);
            let name = crate::logic::photo::file::name("2026-12-26T10:20:30", 2);
            let f = Saved {
                place: Place::Data,
                path: ["photos", &name].iter().collect(),
                fell_back: true,
            };
            o.note = f.notes(None).0;
            o.row = Row::Pose;
        }
        self.photo_show(&mut s, 0.0);
        self.session = Some(s);
    }

    pub(super) fn photo_tour_end(&mut self) {
        if let Some(mut s) = self.session.take() {
            self.photo_close(&mut s, Why::Left);
            self.session = Some(s);
        }
    }

    /// Something on the page was clicked.
    pub(super) fn photo_clicked(&mut self, c: Click) {
        if let Some(o) = &mut self.photo.open {
            o.page.clicked(c);
        }
    }
}

fn is_emote(a: AnimState) -> bool {
    EMOTES
        .iter()
        .any(|e| emote_pose(e.id).is_some_and(|(p, _)| p == a))
}

/// An emote over the player's head, in the picture only.
fn bubble(s: &mut Session, id: u8) -> Gd<Node2D> {
    let mut node = Node2D::new_alloc();
    node.set_name("PhotoEmote");
    let mut sp = Sprite2D::new_alloc();
    if let Some(t) = theme::emote_icon(id) {
        sp.set_texture(&t);
    }
    sp.set_offset(Vector2::new(0.0, -9.0));
    sp.set_material(&lighting::unshaded_material());
    node.add_child(&sp);
    node.set_position(Vector2::new(0.0, -40.0));
    node.set_z_index(30);
    s.player.add_child(&node);
    node
}
